use std::path::PathBuf;

use laravel::db::{self, values};
use laravel::model::{create, update};
use laravel::task;

use crate::analysis::{self, StepDraft};
use crate::git::CommitFiles;
use crate::models::{
    AdherenceStatus, ExplanationStatus, LinkDirection, Repository, Review, ReviewRound, RoundStatus, Step, StepLink,
};

/// Analyzes a round's diff and saves the steps of its review script, then opens the round for review.
/// The steps the AI explains wait for their turn, which the caller starts. Running it again replaces the steps, so a retried job never leaves duplicates.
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
                explanation_status: draft.kind.is_explained().then_some(ExplanationStatus::Queued),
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
    })
    .await?;

    Ok(())
}
