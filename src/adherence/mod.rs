//! How a round's change compares to what was asked for in the agent's session: what is missing, and what nobody asked
//! for. Made on its own once the script is ready, and again when the reviewer asks for it.

mod prompt;

use laravel::model::update;

pub use prompt::script;

use crate::agents::{self, AgentFailed, ClaudeCode, Permissions, Task};
use crate::jobs::AnalyzeAdherence;
use crate::models::{Adherence, AdherenceStatus, Repository, Review, ReviewRound, RunPurpose, Step};

/// Starts analyzing a round whose script is ready, when the review knows what was asked for.
pub async fn start(round_id: u64, model: &str) -> laravel::Result<()> {
    let round = ReviewRound::find_or_fail(round_id).await?;
    let review = Review::find_or_fail(round.review_id).await?;

    if review.intent.is_none() {
        return Ok(());
    }

    request(round, model).await
}

/// Starts analyzing the round in the background with `model`.
pub async fn request(mut round: ReviewRound, model: &str) -> laravel::Result<()> {
    update!(round {
        adherence_status: AdherenceStatus::Generating,
        adherence_error: None::<String>,
    })
    .await?;

    AnalyzeAdherence {
        round,
        model: model.to_owned(),
    }
    .dispatch()
    .await?;

    Ok(())
}

/// Asks the agent to compare the round with what was asked and saves the answer, or why there is none.
pub async fn analyze(mut round: ReviewRound, model: &str) -> laravel::Result<()> {
    match generate(&round, model).await {
        Ok(adherence) => {
            update!(round {
                adherence: Some(adherence),
                adherence_status: AdherenceStatus::Ready,
                adherence_error: None::<String>,
            })
            .await?;
        }
        Err(error) => {
            tracing::warn!(round = round.id, %error, "the adherence could not be analyzed");

            let message = match error.downcast_ref::<AgentFailed>() {
                Some(failure) => failure.message.clone(),
                None => format!("Não foi possível analisar a aderência: {error}"),
            };

            fail(round, message).await?;
        }
    }

    Ok(())
}

/// Records why the round's adherence could not be analyzed.
pub async fn fail(mut round: ReviewRound, message: impl Into<String>) -> laravel::Result<()> {
    update!(round {
        adherence_status: AdherenceStatus::Failed,
        adherence_error: message.into(),
    })
    .await?;

    Ok(())
}

async fn generate(round: &ReviewRound, model: &str) -> laravel::Result<Adherence> {
    let review = Review::find_or_fail(round.review_id).await?;
    let repository = Repository::find_or_fail(review.repository_id).await?;
    let steps = round.steps().order_by(Step::position).get().await?;
    let intent = review
        .intent
        .as_ref()
        .ok_or_else(|| laravel::Error::msg("the review has no intent to compare the change with"))?;

    let (script, unseen_steps) = prompt::script(&steps);
    let task = Task::new(
        prompt::prompt(intent, &script, round.head_ref.as_deref().unwrap_or("HEAD")),
        &repository.path,
        Permissions::ReadOnly,
    )
    .model(model)
    .output_schema(prompt::output_schema())
    // It starts on its own, so what the reviewer asks meanwhile never waits for it...
    .in_background(true);

    let outcome = agents::run(
        &ClaudeCode::configured(),
        RunPurpose::Intent,
        Some(review.id),
        task,
        |_| {},
    )
    .await?;

    outcome
        .structured_output
        .and_then(|output| prompt::adherence(output, &steps, model, unseen_steps))
        .ok_or_else(|| {
            AgentFailed {
                run_id: outcome.run.id,
                message: "O agente não devolveu a análise no formato pedido.".to_owned(),
            }
            .into()
        })
}
