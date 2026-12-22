//! Dividing a large round into parts: the panel offers it when the round is over the limits of its repository, the
//! dependency graph says which steps go together, and the reviewer decides. The AI only names the parts.

mod prompt;
mod split;

use std::collections::HashMap;

use laravel::db;
use laravel::model::{create, update};

pub use split::split;

use crate::actions;
use crate::agents::{self, AgentFailed, ClaudeCode, Permissions, Task};
use crate::explanations;
use crate::jobs::TitleParts;
use crate::models::{
    Repository, RepositorySettings, Review, ReviewRound, RoundPart, RunPurpose, Split, Step, TitlesStatus,
};

/// Added to every position while the steps change places, as two of a round can't share one even for a moment.
const OUT_OF_THE_WAY: u32 = 1_000_000;

/// Whether the round is over the limits, by its steps with something to review or by the time they should take.
pub fn is_large(round: &ReviewRound, steps: &[Step], limits: &RepositorySettings) -> bool {
    let reviewable = steps.iter().filter(|step| step.kind.is_reviewable()).count();

    reviewable > limits.max_steps as usize
        || round
            .estimated_minutes
            .is_some_and(|minutes| minutes > limits.max_minutes)
}

/// The parts the round could be divided into, as the ids of the steps of each one. None when it is within the limits,
/// already divided, or made of steps that can't be told apart.
pub fn propose(
    round: &ReviewRound,
    steps: &[Step],
    dependencies: &HashMap<u64, Vec<u64>>,
    limits: &RepositorySettings,
) -> Option<Vec<Vec<u64>>> {
    if round.split == Some(Split::Accepted) || !is_large(round, steps, limits) {
        return None;
    }

    let parts = split(steps, dependencies, limits);

    (parts.len() > 1).then(|| {
        parts
            .into_iter()
            .map(|part| part.into_iter().map(|index| steps[index].id).collect())
            .collect()
    })
}

/// The round's parts, in the order they are reviewed; empty when it goes as a single script.
pub async fn of(round: &ReviewRound) -> laravel::Result<Vec<RoundPart>> {
    round.parts().order_by(RoundPart::position).get().await
}

/// Divides the round into the parts the panel proposes, numbering its steps again part by part, and asks the AI for
/// their titles.
pub async fn divide(review: &Review, round: ReviewRound) -> laravel::Result<()> {
    if round.split == Some(Split::Accepted) {
        return Ok(());
    }

    let repository = Repository::find_or_fail(review.repository_id).await?;
    let steps = round.steps().order_by(Step::position).get().await?;
    let dependencies = actions::steps::dependencies(&steps).await?;

    let Some(proposal) = propose(&round, &steps, &dependencies, &repository.settings) else {
        laravel::abort!(409, "Esta rodada cabe em um roteiro único.");
    };

    let is_divided = db::transaction(async |_| {
        // Two clicks at once would divide it twice, so only one of them gets to...
        let taken = update!(ReviewRound::query()
            .filter(ReviewRound::id.eq(round.id))
            .filter(ReviewRound::split.is_null() | ReviewRound::split.ne(Split::Accepted)) {
            split: Split::Accepted,
            titles_status: TitlesStatus::Generating,
            titles_error: None::<String>,
            numbered_at: laravel::now(),
        })
        .await?;

        if taken == 0 {
            return Ok(false);
        }

        let order: Vec<u64> = proposal.iter().flatten().copied().collect();
        number(&round, &order).await?;

        for (index, ids) in proposal.iter().enumerate() {
            let part = create!(RoundPart {
                round: &round,
                position: index as u32 + 1,
            })
            .await?;

            update!(Step::query().filter(Step::id.is_in(ids)) { part_id: part.id }).await?;
        }

        Ok(true)
    })
    .await?;

    if is_divided {
        request_titles(ReviewRound::find_or_fail(round.id).await?, review).await?;
    }

    Ok(())
}

/// Keeps the round as a single script, or puts it back together in the order it had. The decisions stay either way.
pub async fn keep_whole(mut round: ReviewRound) -> laravel::Result<()> {
    db::transaction(async |_| {
        if round.split == Some(Split::Accepted) {
            // Steps are saved in script order, so their ids tell the one from before the parts...
            let steps = round.steps().order_by(Step::id).get().await?;
            let order: Vec<u64> = steps.iter().map(|step| step.id).collect();

            number(&round, &order).await?;
            round.parts().delete().await?;
            update!(round {
                numbered_at: laravel::now()
            })
            .await?;
        }

        update!(round {
            split: Split::Declined,
            titles_status: None::<TitlesStatus>,
            titles_error: None::<String>,
        })
        .await?;

        Ok(())
    })
    .await
}

/// Gives the round's steps the places they have in `order`.
async fn number(round: &ReviewRound, order: &[u64]) -> laravel::Result<()> {
    Step::query()
        .filter(Step::round_id.eq(round.id))
        .increment(Step::position, OUT_OF_THE_WAY)
        .await?;

    for (index, &id) in order.iter().enumerate() {
        update!(Step::query().filter(Step::id.eq(id)) { position: index as u32 + 1 }).await?;
    }

    Ok(())
}

/// Asks the AI for the titles of the round's parts, in the background, with the model picked when the review was opened.
pub async fn request_titles(mut round: ReviewRound, review: &Review) -> laravel::Result<()> {
    update!(round {
        titles_status: TitlesStatus::Generating,
        titles_error: None::<String>,
    })
    .await?;

    TitleParts {
        round,
        model: review
            .model
            .clone()
            .unwrap_or_else(|| explanations::default_model().to_owned()),
    }
    .dispatch()
    .await?;

    Ok(())
}

/// Asks the agent for the titles and saves them, or why there are none.
pub async fn title(round: ReviewRound, model: &str) -> laravel::Result<()> {
    let parts = of(&round).await?;

    // The reviewer went back to a single script while this waited for its turn...
    if parts.is_empty() {
        return Ok(());
    }

    let titles = match generate(&round, &parts, model).await {
        Ok(titles) => titles,
        Err(error) => {
            tracing::warn!(round = round.id, %error, "the parts could not be named");

            let message = match error.downcast_ref::<AgentFailed>() {
                Some(failure) => failure.message.clone(),
                None => format!("Não foi possível dar títulos às partes: {error}"),
            };

            return fail(&parts, message).await;
        }
    };

    db::transaction(async |_| {
        for (part, title) in parts.iter().zip(titles) {
            update!(RoundPart::query().filter(RoundPart::id.eq(part.id)) { title }).await?;
        }

        finish(&parts, TitlesStatus::Ready, None).await
    })
    .await
}

/// Records why the parts have no titles.
pub async fn fail(parts: &[RoundPart], message: impl Into<String>) -> laravel::Result<()> {
    finish(parts, TitlesStatus::Failed, Some(message.into())).await
}

/// Ends the wait for the titles of `parts`. The round may have been put back together, and even divided again, since they
/// were asked for, and then the wait is no longer about these.
async fn finish(parts: &[RoundPart], status: TitlesStatus, error: Option<String>) -> laravel::Result<()> {
    let Some(first) = parts.first() else {
        return Ok(());
    };

    if !RoundPart::query().filter(RoundPart::id.eq(first.id)).exists().await? {
        return Ok(());
    }

    update!(ReviewRound::query().filter(ReviewRound::id.eq(first.round_id)) {
        titles_status: status,
        titles_error: error,
    })
    .await?;

    Ok(())
}

async fn generate(round: &ReviewRound, parts: &[RoundPart], model: &str) -> laravel::Result<Vec<String>> {
    let review = Review::find_or_fail(round.review_id).await?;
    let repository = Repository::find_or_fail(review.repository_id).await?;
    let steps = round.steps().order_by(Step::position).get().await?;

    let task = Task::new(
        prompt::prompt(review.intent.as_ref(), parts, &steps, round.head_ref.as_deref()),
        &repository.path,
        Permissions::ReadOnly,
    )
    .model(model)
    .output_schema(prompt::output_schema(parts.len()));

    let outcome = agents::run(
        &ClaudeCode::configured(),
        RunPurpose::TitleParts,
        Some(review.id),
        task,
        |_| {},
    )
    .await?;

    outcome
        .structured_output
        .and_then(|output| prompt::titles(output, parts.len()))
        .ok_or_else(|| {
            AgentFailed {
                run_id: outcome.run.id,
                message: "O agente não devolveu os títulos no formato pedido.".to_owned(),
            }
            .into()
        })
}
