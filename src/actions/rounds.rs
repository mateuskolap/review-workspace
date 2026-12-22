use std::path::{Path, PathBuf};

use laravel::db::{self, col, values};
use laravel::model::{create, update};
use laravel::task;
use serde::Serialize;

use crate::analysis::{self, StepDraft};
use crate::batch::Destination;
use crate::explanations;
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

/// Whether the reviewed branch got something since the round, for the next one to show.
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

/// Opens the round after `round`, with only what the branch got since, or none when it got nothing. What the agent
/// still owes is checked in it, and a completed review goes back to being open.
pub async fn open_next(review: &Review, round: &ReviewRound) -> laravel::Result<Option<ReviewRound>> {
    let repository = Repository::find_or_fail(review.repository_id).await?;
    let root = Path::new(&repository.path);
    let destination = Destination::of(review, &repository).await;
    let head_ref = round
        .head_ref
        .as_deref()
        .ok_or_else(|| laravel::Error::msg("the round has no commit to start from"))?;

    let snapshot = Snapshot::since(
        root,
        head_ref,
        &branches(review, root),
        destination.folder.as_deref().unwrap_or(root),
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

    let mut review = review.clone();
    let next = db::transaction(async |_| {
        let has_requests = requests::has_outstanding(review.id).await?;

        // The number is unique in the review, so opening it twice at once fails instead of making two...
        let next = create!(ReviewRound {
            review: &review,
            number: round.number + 1,
            base_ref: &snapshot.base_ref,
            head_ref: &snapshot.head_ref,
            diff_snapshot: &snapshot.diff,
            uncommitted_files: snapshot.uncommitted_files.clone(),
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

    Ok(Some(next))
}

/// The names the reviewed branch may have: the agent commits to the local one, even when `origin/feature` is what was
/// reviewed.
fn branches(review: &Review, root: &Path) -> Vec<String> {
    let Source::Branches { head, .. } = &review.source;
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
    let review = Review::find_or_fail(round.review_id).await?;
    let repository = Repository::find_or_fail(review.repository_id).await?;

    let (Some(base_ref), Some(head_ref)) = (round.base_ref.clone(), round.head_ref.clone()) else {
        return Err(laravel::Error::msg("the round has no commits to analyze"));
    };

    let root = PathBuf::from(repository.path);
    let diff = round.diff_snapshot.clone();

    let drafts = task::spawn_blocking(move || -> laravel::Result<Vec<StepDraft>> {
        let files = CommitFiles::open(&root, &base_ref, &head_ref)?;

        Ok(analysis::analyze(&diff, &files))
    })
    .await??;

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
            status: RoundStatus::InReview
        })
        .await?;

        Ok(())
    })
    .await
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
