use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use laravel::db::{self, col};
use laravel::model::{create, update};
use laravel::task;
use serde::Serialize;

use crate::git::CommitFiles;
use crate::git::diff::{self, FileDiff, FileStatus, LineKind};
use crate::models::{
    ChangeRequest, Decision, LinkDirection, Repository, RequestKind, ReviewRound, Step, StepKind, StepLink,
};

/// Records the reviewer's decision about a step, replacing the previous one. A request for a change or a revert
/// leaves a pending request for the batch; any other decision, including going back to pending, drops it.
pub async fn decide(mut step: Step, decision: Decision, body: Option<String>) -> laravel::Result<Step> {
    let body = body.map(|body| body.trim().to_owned()).filter(|body| !body.is_empty());

    db::transaction(async |_| {
        ChangeRequest::query()
            .filter(ChangeRequest::step_id.eq(step.id))
            .delete()
            .await?;

        update!(step { decision }).await?;

        let kind = match decision {
            Decision::ChangeRequested => RequestKind::Change,
            Decision::RevertRequested => RequestKind::Revert,
            _ => return Ok(()),
        };

        create!(ChangeRequest {
            step: &step,
            kind,
            body,
        })
        .await?;

        Ok(())
    })
    .await?;

    Ok(step)
}

/// Adds the time the reviewer spent looking at the step.
pub async fn add_time(mut step: Step, seconds: u32) -> laravel::Result<()> {
    step.increment(Step::time_spent_seconds, seconds).await?;

    Ok(())
}

/// What each step uses among the steps of its round: the ids of the steps before it, in the order of the whole script.
pub async fn dependencies(steps: &[Step]) -> laravel::Result<HashMap<u64, Vec<u64>>> {
    let ids: Vec<u64> = steps.iter().map(|step| step.id).collect();
    let links: Vec<(u64, u64)> = db::table("step_dependencies")
        .filter(col("step_id").is_in(&ids))
        .get()
        .await?;

    let mut dependencies: HashMap<u64, Vec<u64>> = HashMap::new();

    for (step, used) in links {
        dependencies.entry(step).or_default().push(used);
    }

    // Steps are saved in script order, so their ids tell it, even after the round is divided into parts...
    for used in dependencies.values_mut() {
        used.sort_unstable();
    }

    Ok(dependencies)
}

/// Who calls the step's symbols and whom they call, each in the order the analysis found them (file and line).
pub async fn links(step: &Step) -> laravel::Result<(Vec<StepLink>, Vec<StepLink>)> {
    let links = step.links().order_by(StepLink::id).get().await?;

    Ok(links
        .into_iter()
        .partition(|link| link.direction == LinkDirection::Caller))
}

/// A file the step changes, whole as it is after the change, with the step's own lines marked as in its diff.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FileView {
    pub path: String,
    pub lines: Vec<ViewLine>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ViewLine {
    pub kind: ViewLineKind,
    pub old_number: Option<u32>,
    pub new_number: Option<u32>,
    pub text: String,
}

/// Only the step's own lines are added or removed: what other steps changed in the file shows as it is now.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ViewLineKind {
    Context,
    Added,
    Removed,
}

/// The files the step changes, whole, so the reviewer sees the code around the change. None when a file can't be
/// read whole, as in a review of a patch, which has no commits, or of a repository that moved or lost the commits;
/// the page then shows the diff alone. Moved and
/// generated steps, collapsed in the script, keep their diff alone too.
pub async fn file_views(
    step: &Step,
    round: &ReviewRound,
    repository: &Repository,
) -> laravel::Result<Option<Vec<FileView>>> {
    if matches!(step.kind, StepKind::Moved | StepKind::Generated) {
        return Ok(None);
    }

    let (Some(base), Some(head)) = (round.base_ref.clone(), round.head_ref.clone()) else {
        return Ok(None);
    };

    let step_files = step.file_diffs();
    let round_files = diff::parse(&round.diff_snapshot);
    let root = PathBuf::from(&repository.path);
    let paths: Vec<String> = step_files.iter().map(|file| file.path.clone()).collect();

    let contents = task::spawn_blocking(move || {
        let commits = CommitFiles::open(&root, &base, &head).ok()?;

        Some(paths.iter().map(|path| commits.at_head(path)).collect::<Vec<_>>())
    })
    .await?;

    let Some(contents) = contents else {
        return Ok(None);
    };

    let mut views = Vec::new();

    for (step_file, content) in step_files.iter().zip(contents) {
        let Some(round_file) = round_files
            .iter()
            .find(|file| file.path == step_file.path && !file.binary)
        else {
            return Ok(None);
        };

        // A deleted file is all in its diff; any other must be read at the head commit...
        let content = match (content, step_file.status) {
            (Some(content), _) => content,
            (None, FileStatus::Deleted) => String::new(),
            (None, _) => return Ok(None),
        };

        views.push(whole(step_file, round_file, &content));
    }

    Ok(Some(views))
}

/// Walks the file's changes in the round, filling the stretches between them with the file's unchanged code.
fn whole(step_file: &FileDiff, round_file: &FileDiff, content: &str) -> FileView {
    let step_lines = step_file.hunks.iter().flat_map(|hunk| &hunk.lines);
    let added: HashSet<u32> = step_lines
        .clone()
        .filter(|line| line.kind == LineKind::Added)
        .filter_map(|line| line.new_number)
        .collect();
    let removed: HashSet<u32> = step_lines
        .filter(|line| line.kind == LineKind::Removed)
        .filter_map(|line| line.old_number)
        .collect();

    let code: Vec<&str> = content.lines().collect();
    let mut lines = Vec::new();
    let (mut old, mut new) = (1, 1);

    for hunk in &round_file.hunks {
        unchanged(&mut lines, &code, &mut old, &mut new, hunk.new_before);

        for line in &hunk.lines {
            let kind = match line.kind {
                LineKind::Context => ViewLineKind::Context,
                LineKind::Added if line.new_number.is_some_and(|number| added.contains(&number)) => ViewLineKind::Added,
                LineKind::Added => ViewLineKind::Context,
                LineKind::Removed if line.old_number.is_some_and(|number| removed.contains(&number)) => {
                    ViewLineKind::Removed
                }
                LineKind::Removed | LineKind::NoNewline => continue,
            };

            lines.push(ViewLine {
                kind,
                old_number: line.old_number,
                new_number: line.new_number,
                text: line.text.clone(),
            });
        }

        old = hunk.old_before + 1 + hunk.lines.iter().filter(|line| line.old_number.is_some()).count() as u32;
        new = hunk.new_before + 1 + hunk.lines.iter().filter(|line| line.new_number.is_some()).count() as u32;
    }

    unchanged(&mut lines, &code, &mut old, &mut new, code.len() as u32);

    FileView {
        path: step_file.path.clone(),
        lines,
    }
}

/// The unchanged lines from where the walk is up to the given line of the new file.
fn unchanged(lines: &mut Vec<ViewLine>, code: &[&str], old: &mut u32, new: &mut u32, last: u32) {
    while *new <= last {
        let Some(text) = code.get(*new as usize - 1) else {
            return;
        };

        lines.push(ViewLine {
            kind: ViewLineKind::Context,
            old_number: Some(*old),
            new_number: Some(*new),
            text: (*text).to_owned(),
        });
        *old += 1;
        *new += 1;
    }
}
