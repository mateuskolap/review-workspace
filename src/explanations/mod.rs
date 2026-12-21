//! The AI's explanation of a step of a review script, made only when the reviewer asks for it, with the model they
//! picked.

mod prompt;

use std::path::PathBuf;

use laravel::model::update;
use laravel::task;

use crate::actions;
use crate::agents::{self, Agent, AgentFailed, ClaudeCode, Permissions, Task};
use crate::git::CommitFiles;
use crate::jobs::ExplainStep;
use crate::models::{Explanation, ExplanationStatus, Repository, Review, ReviewRound, RunPurpose, Step};

/// Whether `model` is one the reviewer may pick for explanations.
pub fn offers(model: &str) -> bool {
    ClaudeCode::configured()
        .models()
        .iter()
        .any(|offered| offered.id == model)
}

/// Starts explaining the step in the background with `model`.
pub async fn request(mut step: Step, model: &str) -> laravel::Result<Step> {
    update!(step {
        explanation_status: ExplanationStatus::Generating,
        explanation_error: None::<String>,
    })
    .await?;

    ExplainStep {
        step: step.clone(),
        model: model.to_owned(),
    }
    .dispatch()
    .await?;

    Ok(step)
}

/// Asks the agent to explain the step and saves the explanation, or why it could not be made.
pub async fn explain(mut step: Step, model: &str) -> laravel::Result<()> {
    match generate(&step, model).await {
        Ok(explanation) => {
            update!(step {
                explanation: Some(explanation),
                explanation_status: ExplanationStatus::Ready,
                explanation_error: None::<String>,
            })
            .await?;
        }
        Err(error) => {
            tracing::warn!(step = step.id, %error, "the step could not be explained");

            let message = match error.downcast_ref::<AgentFailed>() {
                Some(failure) => failure.message.clone(),
                None => format!("Não foi possível gerar a explicação: {error}"),
            };

            fail(step, message).await?;
        }
    }

    Ok(())
}

/// Records why the step's explanation could not be made.
pub async fn fail(mut step: Step, message: impl Into<String>) -> laravel::Result<()> {
    update!(step {
        explanation_status: ExplanationStatus::Failed,
        explanation_error: message.into(),
    })
    .await?;

    Ok(())
}

async fn generate(step: &Step, model: &str) -> laravel::Result<Explanation> {
    let round = ReviewRound::find_or_fail(step.round_id).await?;
    let review = Review::find_or_fail(round.review_id).await?;
    let repository = Repository::find_or_fail(review.repository_id).await?;

    let (Some(base_ref), Some(head_ref)) = (round.base_ref.clone(), round.head_ref.clone()) else {
        return Err(laravel::Error::msg("the round has no commits to read the code from"));
    };

    let files = prompt::files(step);
    let (diff, blocks) = prompt::labeled_diff(&files);

    let root = PathBuf::from(&repository.path);
    let (base, head) = (base_ref.clone(), head_ref.clone());
    let paths: Vec<(String, String)> = files
        .iter()
        .map(|file| (file.before_path().to_owned(), file.path.clone()))
        .collect();

    let versions = task::spawn_blocking(move || -> laravel::Result<Vec<prompt::Versions>> {
        let commits = CommitFiles::open(&root, &base, &head)?;

        Ok(paths
            .into_iter()
            .map(|(before, after)| prompt::Versions {
                before: commits.at_base(&before),
                after: commits.at_head(&after),
            })
            .collect())
    })
    .await??;

    let context = prompt::Context {
        step,
        base_ref: &base_ref,
        head_ref: &head_ref,
        surroundings: prompt::surroundings(&files, &versions),
        dependencies: explained_dependencies(step).await?,
    };

    let task = Task::new(
        prompt::prompt(&context, &diff, &blocks),
        &repository.path,
        Permissions::ReadAndCommands,
    )
    .model(model)
    .output_schema(prompt::output_schema(&blocks, prompt::Size::of(step)));

    let outcome = agents::run(
        &ClaudeCode::configured(),
        RunPurpose::Explain,
        Some(review.id),
        task,
        |_| {},
    )
    .await?;

    outcome
        .structured_output
        .and_then(|output| prompt::explanation(output, &blocks, model))
        .ok_or_else(|| {
            AgentFailed {
                run_id: outcome.run.id,
                message: "O agente não devolveu a explicação no formato pedido.".to_owned(),
            }
            .into()
        })
}

/// The steps this one uses whose explanation is ready, in script order.
async fn explained_dependencies(step: &Step) -> laravel::Result<Vec<Step>> {
    let used = actions::steps::dependencies(std::slice::from_ref(step))
        .await?
        .remove(&step.id)
        .unwrap_or_default();

    Step::query()
        .filter(Step::id.is_in(&used))
        .filter(Step::explanation_status.eq(ExplanationStatus::Ready))
        .order_by(Step::position)
        .get()
        .await
}
