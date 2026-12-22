use std::path::{Path, PathBuf};

use laravel::db::{self, col, values};
use laravel::model::{create, update};
use laravel::task;
use serde::Serialize;

use crate::actions::{self, estimates::Pace};
use crate::analysis::{self, StepDraft};
use crate::batch::Destination;
use crate::explanations;
use crate::git::patch::{self, ChangedFile, Patch};
use crate::git::{self, CommitFiles, Snapshot, SnapshotError};
use crate::jobs::AnalyzeRound;
use crate::models::{
    AdherenceStatus, EvaluationStatus, LinkDirection, Repository, Review, ReviewRound, ReviewStatus, RoundStatus,
    Source, Step, StepLink,
};
use crate::requests;

/// A round without its diff, which can be large.
#[derive(Clone, Debug, PartialEq, db::FromRow, Serialize)]
pub struct RoundSummary {
    pub id: u64,
    pub number: u32,
    pub status: RoundStatus,
    pub base_ref: Option<String>,
    pub head_ref: Option<String>,
}

/// The review's rounds, the first one first.
pub async fn summaries(review_id: u64) -> laravel::Result<Vec<RoundSummary>> {
    db::table("review_rounds")
        .select(["id", "number", "status", "base_ref", "head_ref"])
        .filter(col("review_id").eq(review_id))
        .order_by("number")
        .get()
        .await
}

/// The round with that number, or the latest one.
pub async fn numbered(review: &Review, number: Option<u32>) -> laravel::Result<ReviewRound> {
    match number {
        Some(number) => review.rounds().filter(ReviewRound::number.eq(number)),
        None => review.rounds().order_by(ReviewRound::number.desc()),
    }
    .first_or_fail()
    .await
}

/// Keeps the step the reviewer opened as the place to go on from. What they look at in a round that is over doesn't
/// count.
pub async fn remember_step(round: &mut ReviewRound, step: &Step) -> laravel::Result<()> {
    if round.status == RoundStatus::InReview && round.last_step_id != Some(step.id) {
        update!(round { last_step_id: step.id }).await?;
    }

    Ok(())
}

/// Whether the reviewed branch got something since the round, for the next one to show. Nobody knows of a patch, whose next
/// version the reviewer brings.
pub fn has_news(review: &Review, repository: &Repository, round: &ReviewRound) -> bool {
    let root = Path::new(&repository.path);
    let Some(head_ref) = &round.head_ref else {
        return false;
    };

    match git::new_tip(root, head_ref, &branches(review, root)) {
        Ok(tip) => tip.is_some(),
        Err(error) => {
            tracing::warn!(%error, round = round.id, "the branch could not be compared with the round");

            false
        }
    }
}

/// Opens the round after `round`, with only what the branch got since, or none when it got nothing.
pub async fn open_next(review: &Review, round: &ReviewRound) -> laravel::Result<Option<ReviewRound>> {
    let repository = Repository::find_or_fail(review.repository_id).await?;
    let root = Path::new(&repository.path);
    let head_ref = round
        .head_ref
        .as_deref()
        .ok_or_else(|| laravel::Error::msg("the round has no commit to start from"))?;
    let folder = Destination::of(review, &repository)
        .await
        .and_then(|destination| destination.folder);

    let snapshot = Snapshot::since(
        root,
        head_ref,
        &branches(review, root),
        folder.as_deref().unwrap_or(root),
    )
    .await;
    let snapshot = match snapshot {
        Ok(Some(snapshot)) => snapshot,
        Ok(None) => return Ok(None),
        Err(SnapshotError::UnknownBranch(branch)) => {
            return Err(laravel::Error::msg(format!("the branch {branch} no longer exists")));
        }
        Err(error) => return Err(error.into()),
    };

    let next = open_after(
        review,
        round,
        Content {
            base_ref: Some(snapshot.base_ref),
            head_ref: Some(snapshot.head_ref),
            diff: snapshot.diff,
            patch: None,
            uncommitted_files: snapshot.uncommitted_files,
        },
    )
    .await?;

    Ok(Some(next))
}

/// Opens the round after `round` with what a new patch changed since the one of that round, or none when it changed
/// nothing. The new patch has the whole change again, and not only the corrections.
pub async fn open_next_patch(review: &Review, round: &ReviewRound, text: &str) -> laravel::Result<Option<ReviewRound>> {
    let patch = actions::reviews::read_patch(text).await?;
    let earlier = round.patch.clone();
    let diff = task::spawn_blocking(move || changes(&patch, earlier.as_deref()).map(|files| patch::diff_of(&files)))
        .await?
        .ok_or_else(|| laravel::Error::msg("the round has no patch to compare with"))?;

    if diff.is_empty() {
        return Ok(None);
    }

    let next = open_after(
        review,
        round,
        Content {
            base_ref: None,
            head_ref: None,
            diff,
            patch: Some(text.to_owned()),
            uncommitted_files: Vec::new(),
        },
    )
    .await?;

    Ok(Some(next))
}

/// What a patch changed since an earlier one.
fn changes(patch: &Patch, earlier: Option<&str>) -> Option<Vec<ChangedFile>> {
    Some(patch.since(&Patch::read(earlier?)?))
}

/// What a round is made of.
struct Content {
    base_ref: Option<String>,
    head_ref: Option<String>,
    diff: String,
    patch: Option<String>,
    uncommitted_files: Vec<String>,
}

/// Opens the round that follows `round`. What the agent still owes is checked in it, and a completed review goes back to
/// being open.
async fn open_after(review: &Review, round: &ReviewRound, content: Content) -> laravel::Result<ReviewRound> {
    let mut review = review.clone();
    let next = db::transaction(async |_| {
        let has_requests = requests::has_outstanding(review.id).await?;

        // The number is unique in the review, so opening it twice at once fails instead of making two...
        let next = create!(ReviewRound {
            review: &review,
            number: round.number + 1,
            base_ref: content.base_ref.as_deref(),
            head_ref: content.head_ref.as_deref(),
            diff_snapshot: &content.diff,
            patch: content.patch.as_deref(),
            uncommitted_files: content.uncommitted_files.clone(),
            status: RoundStatus::Analyzing,
            // It waits for the script, and the page shows both on their way from the start...
            evaluation_status: has_requests.then_some(EvaluationStatus::Generating),
        })
        .await?;

        requests::follow(review.id, &next).await?;
        update!(review {
            status: ReviewStatus::Open
        })
        .await?;

        Ok(next)
    })
    .await?;

    AnalyzeRound {
        round: next.clone(),
        model: review.model.unwrap_or_else(|| explanations::default_model().to_owned()),
    }
    .dispatch()
    .await?;

    Ok(next)
}

/// The names the reviewed branch may have: the agent commits to the local one, even when `origin/feature` is what was
/// reviewed. None in a review of a patch.
fn branches(review: &Review, root: &Path) -> Vec<String> {
    let Source::Branches { head, .. } = &review.source else {
        return Vec::new();
    };
    let local = git::checkout_name(root, head);

    if local == *head {
        vec![local]
    } else {
        vec![local, head.clone()]
    }
}

/// Analyzes a round's diff and saves the steps of its review script, then opens the round for review. Running it again
/// replaces the steps, so a retried job never leaves duplicates.
pub async fn analyze(round: ReviewRound) -> laravel::Result<()> {
    let drafts = match &round.patch {
        Some(patch) => drafts_of_patch(&round, patch.clone()).await?,
        None => drafts_of_commits(&round).await?,
    };

    let pace = Pace::of_reviewer().await?;
    let seconds: Vec<u32> = drafts
        .iter()
        .map(|draft| pace.seconds(draft.kind, draft.language, draft.lines_changed))
        .collect();

    let mut round = round;

    db::transaction(async |_| {
        Step::query().filter(Step::round_id.eq(round.id)).delete().await?;

        // A step only points at steps before it, so each one's id is known by the time it is needed...
        let mut ids: Vec<u64> = Vec::with_capacity(drafts.len());

        for (index, draft) in drafts.iter().enumerate() {
            let step = create!(Step {
                round: &round,
                position: index as u32 + 1,
                kind: draft.kind,
                language: draft.language,
                file_path: &draft.file_path,
                symbol_name: draft.symbol_name.as_deref(),
                symbol_kind: draft.symbol_kind,
                change_type: draft.change_type,
                diff: &draft.diff,
                lines_changed: draft.lines_changed,
                estimated_seconds: seconds[index],
                tests_step_id: draft.tests.map(|tested| ids[tested]),
                previous_file_path: draft.previous_file_path.as_deref(),
                previous_symbol_name: draft.previous_symbol_name.as_deref(),
            })
            .await?;

            for &used in &draft.depends_on {
                db::table("step_dependencies")
                    .insert(values! { step_id: step.id, depends_on_step_id: ids[used] })
                    .await?;
            }

            ids.push(step.id);
        }

        // A caller may come later in the script, so the links wait for every step to have its id...
        for (draft, &step_id) in drafts.iter().zip(&ids) {
            let directions = [
                (LinkDirection::Caller, &draft.callers),
                (LinkDirection::Callee, &draft.callees),
            ];

            for (direction, links) in directions {
                for link in links {
                    create!(StepLink {
                        step_id,
                        direction,
                        file_path: &link.file_path,
                        symbol_name: &link.symbol_name,
                        symbol_kind: link.symbol_kind,
                        line: link.line,
                        linked_step_id: link.step.map(|linked| ids[linked]),
                    })
                    .await?;
                }
            }
        }

        update!(round {
            status: RoundStatus::InReview,
            estimated_minutes: seconds.iter().sum::<u32>().div_ceil(60),
        })
        .await?;

        Ok(())
    })
    .await
}

async fn drafts_of_commits(round: &ReviewRound) -> laravel::Result<Vec<StepDraft>> {
    let review = Review::find_or_fail(round.review_id).await?;
    let repository = Repository::find_or_fail(review.repository_id).await?;

    let (Some(base_ref), Some(head_ref)) = (round.base_ref.clone(), round.head_ref.clone()) else {
        return Err(laravel::Error::msg("the round has no commits to analyze"));
    };

    let root = PathBuf::from(repository.path);
    let diff = round.diff_snapshot.clone();

    task::spawn_blocking(move || {
        let files = CommitFiles::open(&root, &base_ref, &head_ref)?;

        Ok(analysis::analyze(&diff, &files))
    })
    .await?
}

async fn drafts_of_patch(round: &ReviewRound, text: String) -> laravel::Result<Vec<StepDraft>> {
    let files = files_of_patch(round, text).await?;

    task::spawn_blocking(move || analysis::analyze_patch(&files))
        .await
        .map_err(Into::into)
}

/// What the round shows of its patch, file by file: all of it, or, after the first round, what it changed since the one
/// of the round before.
pub async fn files_of_patch(round: &ReviewRound, text: String) -> laravel::Result<Vec<ChangedFile>> {
    let earlier = ReviewRound::query()
        .filter(ReviewRound::review_id.eq(round.review_id))
        .filter(ReviewRound::number.lt(round.number))
        .order_by(ReviewRound::number.desc())
        .first()
        .await?
        .and_then(|earlier| earlier.patch);
    let is_first = round.number == 1;

    let files = task::spawn_blocking(move || {
        let patch = Patch::read(&text)?;

        if is_first {
            Some(patch.changes())
        } else {
            changes(&patch, earlier.as_deref())
        }
    })
    .await?;

    files.ok_or_else(|| laravel::Error::msg("the round's patch could not be read"))
}

/// Marks a round whose analysis gave up, so the page stops waiting for its script and for what depends on it.
pub async fn fail_analysis(mut round: ReviewRound) -> laravel::Result<()> {
    update!(round {
        status: RoundStatus::Failed,
        adherence_status: None::<AdherenceStatus>,
        evaluation_status: None::<EvaluationStatus>,
    })
    .await?;

    Ok(())
}
