//! The AI's explanation of a step of a review script, checked against the repository's conventions along the way. Made
//! only when the reviewer asks for it, with the model they picked.

mod prompt;

use std::path::PathBuf;

use laravel::db;
use laravel::model::{create, update};
use laravel::task;

use crate::actions::{self, rounds};
use crate::agents::{self, Agent, AgentFailed, ClaudeCode, Permissions, Task};
use crate::conventions::{self, Document};
use crate::git::diff::FileStatus;
use crate::git::patch::ChangedFile;
use crate::jobs::ExplainStep;
use crate::models::{
    ConventionFinding, Explanation, ExplanationStatus, Repository, Review, ReviewRound, RunPurpose, Step, StepKind,
};
use prompt::Violation;
pub use prompt::{PATCH_ONLY, change_label, cut, describe_intent};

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
pub async fn explain(step: Step, model: &str) -> laravel::Result<()> {
    match generate(&step, model).await {
        Ok((explanation, findings)) => save(step, explanation, findings).await,
        Err(error) => {
            tracing::warn!(step = step.id, %error, "the step could not be explained");

            let message = match error.downcast_ref::<AgentFailed>() {
                Some(failure) => failure.message.clone(),
                None => format!("Não foi possível gerar a explicação: {error}"),
            };

            fail(step, message).await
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
    /// The commit under review; none when it is a patch.
    pub head_ref: Option<String>,
    /// What changed, what the step depends on, its diff, and the code around it.
    pub description: String,
    conventions: Vec<Document>,
    blocks: Vec<prompt::Block>,
}

pub async fn context_of(step: &Step) -> laravel::Result<StepContext> {
    let round = ReviewRound::find_or_fail(step.round_id).await?;
    let review = Review::find_or_fail(round.review_id).await?;
    let repository = Repository::find_or_fail(review.repository_id).await?;

    let commits = round.commits();
    // A patch has no commits to read the code from, only its own lines...
    let patched = match round.patch.clone() {
        Some(patch) => rounds::files_of_patch(&round, patch).await?,
        None => Vec::new(),
    };

    // A generated file's diff can be huge and says little, so the agent only learns how to read it...
    let (files, diff, blocks) = if step.kind == StepKind::Generated {
        let mut diff = "Arquivo gerado, com o diff omitido.".to_owned();

        if let Some((base_ref, head_ref)) = commits {
            diff += &format!(" Para ler:\ngit diff {base_ref} {head_ref} -- {}", step.file_path);
        }

        (Vec::new(), diff + "\n", Vec::new())
    } else {
        let files = step.file_diffs();
        let (diff, blocks) = prompt::labeled_diff(&files);

        (files, diff, blocks)
    };

    let root = PathBuf::from(&repository.path);
    let default_branch = repository.default_branch.clone();
    let refs = commits.map(|(base, head)| (base.to_owned(), head.to_owned()));
    let paths: Vec<(String, String)> = files
        .iter()
        .map(|file| (file.before_path().to_owned(), file.path.clone()))
        .collect();

    let (versions, conventions, conventions_ref) = task::spawn_blocking(move || -> laravel::Result<_> {
        let refs = refs.as_ref().map(|(base, head)| (base.as_str(), head.as_str()));
        let commits = conventions::files_of(&root, refs, &default_branch)?;
        let versions: Vec<prompt::Versions> = paths
            .into_iter()
            .map(|(before, after)| {
                if refs.is_none() {
                    return in_patch(&patched, &after);
                }

                let lines = |text: String| text.lines().map(|line| Some(line.to_owned())).collect();

                prompt::Versions {
                    before: commits.at_base(&before).map(lines),
                    after: commits.at_head(&after).map(lines),
                }
            })
            .collect();

        Ok((versions, conventions::read(&commits), commits.head()))
    })
    .await??;

    let context = prompt::Context {
        step,
        commits,
        surroundings: prompt::surroundings(&files, &versions),
        dependencies: explained_dependencies(step).await?,
        intent: review.intent.as_ref(),
        conventions: &conventions,
        conventions_ref: &conventions_ref,
    };
    let description = prompt::describe(&context, &diff, &blocks);

    Ok(StepContext {
        review,
        repository,
        head_ref: round.head_ref.clone(),
        description,
        conventions,
        blocks,
    })
}

/// What the patch shows of the two versions of a file.
fn in_patch(files: &[ChangedFile], path: &str) -> prompt::Versions {
    let Some((file, [before, after])) = files
        .iter()
        .find(|file| file.diff.path == path)
        .and_then(|file| Some((file, file.versions.clone()?)))
    else {
        return prompt::Versions::default();
    };

    prompt::Versions {
        before: Some(before.lines),
        after: (file.diff.status != FileStatus::Deleted).then_some(after.lines),
    }
}

async fn generate(step: &Step, model: &str) -> laravel::Result<(Explanation, Vec<Finding>)> {
    let StepContext {
        review,
        repository,
        head_ref,
        description,
        conventions,
        blocks,
    } = context_of(step).await?;

    let task = Task::new(
        prompt::prompt(step, head_ref.as_deref(), &description, &conventions),
        &repository.path,
        Permissions::ReadAndCommands,
    )
    .model(model)
    .output_schema(prompt::output_schema(&blocks, &conventions, prompt::Size::of(step)));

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
