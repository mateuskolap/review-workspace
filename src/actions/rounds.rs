use std::path::PathBuf;

use laravel::db;
use laravel::model::{create, update};
use laravel::task;

use crate::analysis::{self, StepDraft};
use crate::git::CommitFiles;
use crate::models::{Repository, Review, ReviewRound, RoundStatus, Step};

/// Analyzes a round's diff and saves the steps of its review script, then opens the round for review.
/// Running it again replaces the steps, so a retried job never leaves duplicates.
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

        for (index, draft) in drafts.iter().enumerate() {
            create!(Step {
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
            })
            .await?;
        }

        update!(round {
            status: RoundStatus::InReview
        })
        .await?;

        Ok(())
    })
    .await
}

/// Marks a round whose analysis gave up, so the page stops waiting for its script.
pub async fn fail_analysis(mut round: ReviewRound) -> laravel::Result<()> {
    update!(round {
        status: RoundStatus::Failed
    })
    .await?;

    Ok(())
}
