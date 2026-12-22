//! The AI's explanation of the steps of a review script, checked against the repository's conventions along the way. Once
//! the script is ready its steps are explained on their own, one after the other, and the reviewer may ask for any of
//! them sooner, or again with another model.

mod prompt;

use std::path::PathBuf;

use laravel::db;
use laravel::model::{create, update};
use laravel::task;

use crate::actions;
use crate::agents::{self, Agent, AgentFailed, ClaudeCode, Permissions, Task};
use crate::conventions::{self, Document};
use crate::git::CommitFiles;
use crate::jobs::{ExplainScript, ExplainStep};
use crate::models::{
    ConventionFinding, Explanation, ExplanationStatus, Repository, Review, ReviewRound, RoundStatus, RunPurpose, Step,
    StepKind,
};
use prompt::Violation;
pub use prompt::{change_label, describe_intent};

/// How many steps in a row may fail before the rest of the script is left alone: by then the reason is likely the same
/// for all, such as a usage limit.
const MAX_FAILURES: u32 = 3;

/// Whether `model` is one the reviewer may pick for the AI's tasks.
pub fn offers(model: &str) -> bool {
    ClaudeCode::configured()
        .models()
        .iter()
        .any(|offered| offered.id == model)
}

/// The model of a review opened without picking one.
pub fn default_model() -> &'static str {
    ClaudeCode::configured().models()[0].id
}

/// Starts explaining the step in the background with `model`, ahead of the ones waiting for their turn.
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

/// Starts explaining the next step of the round's script that waits for its turn, if any. Each step starts the next one
/// as it ends, so the queue never fills up with a whole script, and a round that closes or goes away stops it.
/// `failures` counts the steps right before it that failed.
pub async fn explain_script(round_id: u64, model: &str, failures: u32) -> laravel::Result<()> {
    let waiting = || {
        Step::query()
            .filter(Step::round_id.eq(round_id))
            .filter(Step::explanation_status.eq(ExplanationStatus::Queued))
    };

    let is_open = ReviewRound::query()
        .filter(ReviewRound::id.eq(round_id))
        .filter(ReviewRound::status.eq(RoundStatus::InReview))
        .exists()
        .await?;

    if !is_open || failures >= MAX_FAILURES {
        update!(waiting() {
            explanation_status: None::<ExplanationStatus>
        })
        .await?;

        return Ok(());
    }

    while let Some(step) = waiting().order_by(Step::position).first().await? {
        // The reviewer may ask for this very step at the same time...
        let taken = update!(waiting().filter(Step::id.eq(step.id)) {
            explanation_status: ExplanationStatus::Generating,
        })
        .await?;

        if taken > 0 {
            return ExplainScript {
                step,
                model: model.to_owned(),
                failures,
            }
            .dispatch()
            .await
            .map(drop);
        }
    }

    Ok(())
}

/// Asks the agent to explain the step, for the reviewer who waits for it, and saves the explanation, or why it could not
/// be made.
pub async fn explain(step: Step, model: &str) -> laravel::Result<()> {
    make(step, model, false).await.map(drop)
}

/// Explains a step of the script whose turn has come, and goes on to the next one.
pub async fn explain_in_turn(step: Step, model: &str, failures: u32) -> laravel::Result<()> {
    let round_id = step.round_id;
    let is_ready = make(step, model, true).await?;

    explain_script(round_id, model, if is_ready { 0 } else { failures + 1 }).await
}

/// Explains the step, and says whether it could.
async fn make(step: Step, model: &str, in_background: bool) -> laravel::Result<bool> {
    match generate(&step, model, in_background).await {
        Ok((explanation, findings)) => {
            save(step, explanation, findings).await?;

            Ok(true)
        }
        Err(error) => {
            tracing::warn!(step = step.id, %error, "the step could not be explained");

            let message = match error.downcast_ref::<AgentFailed>() {
                Some(failure) => failure.message.clone(),
                None => format!("Não foi possível gerar a explicação: {error}"),
            };

            fail(step, message).await?;

            Ok(false)
        }
    }
}

/// A rule the step breaks, and whether the agent that wrote it had the skill at hand.
struct Finding {
    violation: Violation,
    is_loaded: Option<bool>,
}

async fn save(mut step: Step, explanation: Explanation, findings: Vec<Finding>) -> laravel::Result<()> {
    db::transaction(async |_| {
        // The review may have been deleted while the AI worked...
        if !Step::query().filter(Step::id.eq(step.id)).exists().await? {
            return Ok(());
        }

        step.convention_findings().delete().await?;

        for Finding { violation, is_loaded } in &findings {
            create!(ConventionFinding {
                step: &step,
                skill_path: &violation.source,
                rule: violation.rule.trim(),
                message: violation.message.trim(),
                skill_loaded_by_agent: *is_loaded,
            })
            .await?;
        }

        update!(step {
            explanation: Some(explanation.clone()),
            explanation_status: ExplanationStatus::Ready,
            explanation_error: None::<String>,
        })
        .await?;

        Ok(())
    })
    .await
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

/// A step as the agent is told about it, for its explanation and for its chat.
pub struct StepContext {
    pub review: Review,
    pub repository: Repository,
    pub head_ref: String,
    /// What changed, what the step depends on, its diff, and the code around it.
    pub description: String,
    conventions: Vec<Document>,
    blocks: Vec<prompt::Block>,
}

pub async fn context_of(step: &Step) -> laravel::Result<StepContext> {
    let round = ReviewRound::find_or_fail(step.round_id).await?;
    let review = Review::find_or_fail(round.review_id).await?;
    let repository = Repository::find_or_fail(review.repository_id).await?;

    let (Some(base_ref), Some(head_ref)) = (round.base_ref.clone(), round.head_ref.clone()) else {
        return Err(laravel::Error::msg("the round has no commits to read the code from"));
    };

    // A generated file's diff can be huge and says little, so the agent only learns how to read it...
    let (files, diff, blocks) = if step.kind == StepKind::Generated {
        let command = format!("git diff {base_ref} {head_ref} -- {}\n", step.file_path);

        (
            Vec::new(),
            format!("Arquivo gerado, com o diff omitido. Para ler:\n{command}"),
            Vec::new(),
        )
    } else {
        let files = step.file_diffs();
        let (diff, blocks) = prompt::labeled_diff(&files);

        (files, diff, blocks)
    };

    let root = PathBuf::from(&repository.path);
    let (base, head) = (base_ref.clone(), head_ref.clone());
    let paths: Vec<(String, String)> = files
        .iter()
        .map(|file| (file.before_path().to_owned(), file.path.clone()))
        .collect();

    let (versions, conventions) = task::spawn_blocking(move || -> laravel::Result<_> {
        let commits = CommitFiles::open(&root, &base, &head)?;
        let versions: Vec<prompt::Versions> = paths
            .into_iter()
            .map(|(before, after)| prompt::Versions {
                before: commits.at_base(&before),
                after: commits.at_head(&after),
            })
            .collect();

        Ok((versions, conventions::read(&commits)))
    })
    .await??;

    let context = prompt::Context {
        step,
        base_ref: &base_ref,
        head_ref: &head_ref,
        surroundings: prompt::surroundings(&files, &versions),
        dependencies: explained_dependencies(step).await?,
        intent: review.intent.as_ref(),
        conventions: &conventions,
    };
    let description = prompt::describe(&context, &diff, &blocks);

    Ok(StepContext {
        review,
        repository,
        head_ref,
        description,
        conventions,
        blocks,
    })
}

async fn generate(step: &Step, model: &str, in_background: bool) -> laravel::Result<(Explanation, Vec<Finding>)> {
    let StepContext {
        review,
        repository,
        head_ref,
        description,
        conventions,
        blocks,
    } = context_of(step).await?;

    let task = Task::new(
        prompt::prompt(step, &head_ref, &description, &conventions),
        &repository.path,
        Permissions::ReadAndCommands,
    )
    .model(model)
    .output_schema(prompt::output_schema(&blocks, &conventions, prompt::Size::of(step)))
    .in_background(in_background);

    let outcome = agents::run(
        &ClaudeCode::configured(),
        RunPurpose::Explain,
        Some(review.id),
        task,
        |_| {},
    )
    .await?;

    let (explanation, violations) = outcome
        .structured_output
        .and_then(|output| prompt::explanation(output, &blocks, model))
        .ok_or_else(|| {
            laravel::Error::from(AgentFailed {
                run_id: outcome.run.id,
                message: "O agente não devolveu a explicação no formato pedido.".to_owned(),
            })
        })?;

    let loaded = review.intent.as_ref().map(|intent| intent.skills.as_slice());
    let findings = violations
        .into_iter()
        .filter_map(|violation| {
            let document = conventions.iter().find(|document| document.path == violation.source)?;

            Some(Finding {
                is_loaded: loaded.and_then(|skills| document.is_loaded(skills)),
                violation,
            })
        })
        .collect();

    Ok((explanation, findings))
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
