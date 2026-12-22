//! The reviewer's conversations with the AI: one for each step they ask about, and one for the whole review. Each has
//! a session of its own in the agent, never the one that wrote the code, resumed at each question.

mod prompt;

use std::time::Duration;

use laravel::db;
use laravel::model::{create, update};

use crate::agents::{self, AgentFailed, ClaudeCode, Draft, Outcome, Permissions, Progress, Task};
use crate::explanations;
use crate::jobs::AnswerMessage;
use crate::models::{
    ConventionFinding, Conversation, Message, MessageRole, MessageStatus, Repository, Review, ReviewRound, RunPurpose,
    Step,
};
use crate::parts;

/// How often a growing answer is saved: often enough to read as it is written, without a write per word.
const SAVE_EVERY: Duration = Duration::from_millis(250);

/// The messages of the conversation about the step, or about the whole review when there is no step, oldest first.
pub async fn messages(review: &Review, step: Option<&Step>) -> laravel::Result<Vec<Message>> {
    match conversation(review, step).await? {
        Some(conversation) => conversation.messages().order_by(Message::id).get().await,
        None => Ok(Vec::new()),
    }
}

/// Whether the AI is still answering the last question of the conversation.
pub async fn is_answering(review: &Review, step: Option<&Step>) -> laravel::Result<bool> {
    match conversation(review, step).await? {
        Some(conversation) => {
            conversation
                .messages()
                .filter(Message::status.eq(MessageStatus::Generating))
                .exists()
                .await
        }
        None => Ok(false),
    }
}

/// Adds the reviewer's question to the conversation and starts answering it in the background with `model`.
pub async fn ask(review: &Review, step: Option<&Step>, question: &str, model: &str) -> laravel::Result<()> {
    let existing = conversation(review, step).await?;

    let message = db::transaction(async |_| {
        let conversation = match existing.clone() {
            Some(conversation) => conversation,
            None => {
                create!(Conversation {
                    review_id: review.id,
                    step_id: step.map(|step| step.id),
                })
                .await?
            }
        };

        create!(Message {
            conversation: &conversation,
            role: MessageRole::User,
            content: question,
        })
        .await?;

        create!(Message {
            conversation: &conversation,
            role: MessageRole::Assistant,
            status: MessageStatus::Generating,
            model,
        })
        .await
    })
    .await?;

    AnswerMessage { message }.dispatch().await?;

    Ok(())
}

/// Asks the agent the question before `message` and writes the answer into it as it comes, or why there is none.
pub async fn answer(message: Message) -> laravel::Result<()> {
    if let Err(error) = converse(message.clone()).await {
        tracing::warn!(message = message.id, %error, "the question could not be answered");

        let reason = match error.downcast_ref::<AgentFailed>() {
            Some(failure) => failure.message.clone(),
            None => format!("Não foi possível responder: {error}"),
        };

        fail(message, reason).await?;
    }

    Ok(())
}

/// Records why the question was not answered, keeping what the AI had already written.
pub async fn fail(mut message: Message, reason: impl Into<String>) -> laravel::Result<()> {
    update!(message {
        status: MessageStatus::Failed,
        error: reason.into(),
    })
    .await?;

    Ok(())
}

async fn conversation(review: &Review, step: Option<&Step>) -> laravel::Result<Option<Conversation>> {
    let conversations = Conversation::query().filter(Conversation::review_id.eq(review.id));

    match step {
        Some(step) => conversations.filter(Conversation::step_id.eq(step.id)),
        None => conversations.filter(Conversation::step_id.is_null()),
    }
    .first()
    .await
}

async fn converse(mut message: Message) -> laravel::Result<()> {
    let mut conversation = Conversation::find_or_fail(message.conversation_id).await?;
    let mut earlier = conversation
        .messages()
        .filter(Message::id.lt(message.id))
        .order_by(Message::id)
        .get()
        .await?;
    let question = earlier
        .pop()
        .ok_or_else(|| laravel::Error::msg("the conversation has no question to answer"))?;
    let review = Review::find_or_fail(conversation.review_id).await?;
    let repository = Repository::find_or_fail(review.repository_id).await?;

    let task = |prompt: String| {
        let task = Task::new(prompt, &repository.path, Permissions::ReadAndCommands);

        match &message.model {
            Some(model) => task.model(model),
            None => task,
        }
    };

    if let Some(session_id) = &conversation.agent_session_id {
        // A round that opened since the last answer has another script and other commits, and one that was divided into
        // parts has other numbers...
        let prompt = if is_outdated(&conversation, &earlier, &review).await? {
            [
                opening(&conversation, &review, &repository).await?,
                prompt::question(&question.content),
            ]
            .concat()
        } else {
            prompt::follow_up(&question.content)
        };
        let resumed = task(prompt).resume(session_id);
        let (outcome, progress) = run(resumed, &review, &message).await?;

        // An agent that fails before it starts no longer has the session (Claude Code deletes old ones), so the
        // conversation goes on in a new one, which is told what was said...
        if outcome.is_ok() || progress.session_id.is_some() {
            return finish(&mut conversation, &mut message, outcome, progress).await;
        }
    }

    let prompt = [
        opening(&conversation, &review, &repository).await?,
        prompt::history(&earlier),
        prompt::question(&question.content),
    ]
    .concat();
    let (outcome, progress) = run(task(prompt), &review, &message).await?;

    finish(&mut conversation, &mut message, outcome, progress).await
}

/// Whether the conversation about the whole review went on without the latest round, or before its steps got other
/// numbers. The ones about a step never leave the step's own round, nor tell its number.
async fn is_outdated(conversation: &Conversation, earlier: &[Message], review: &Review) -> laravel::Result<bool> {
    let Some(last) = earlier.last().filter(|_| conversation.step_id.is_none()) else {
        return Ok(false);
    };

    review
        .rounds()
        .filter(ReviewRound::created_at.gt(last.created_at) | ReviewRound::numbered_at.gt(last.created_at))
        .exists()
        .await
}

/// What the agent is told before the first question, and again when another round opens.
async fn opening(conversation: &Conversation, review: &Review, repository: &Repository) -> laravel::Result<String> {
    if let Some(step_id) = conversation.step_id {
        let step = Step::find_or_fail(step_id).await?;
        let context = explanations::context_of(&step).await?;

        let findings = step.convention_findings().order_by(ConventionFinding::id).get().await?;

        return Ok(prompt::about_step(
            &step,
            context.head_ref.as_deref(),
            &context.description,
            &findings,
        ));
    }

    let round = review
        .rounds()
        .order_by(ReviewRound::number.desc())
        .first_or_fail()
        .await?;
    let steps = round.steps().order_by(Step::position).get().await?;

    let parts = parts::of(&round).await?;

    Ok(prompt::about_review(review, repository, &round, &steps, &parts))
}

/// Runs the agent while saving what it writes into `message`, so the page can show the answer as it comes.
async fn run(task: Task, review: &Review, message: &Message) -> laravel::Result<(laravel::Result<Outcome>, Progress)> {
    agents::run_into(
        &ClaudeCode::configured(),
        RunPurpose::Chat,
        review.id,
        task,
        &mut message.clone(),
        SAVE_EVERY,
    )
    .await
}

impl Draft for Message {
    async fn save(&mut self, progress: &Progress) -> laravel::Result<()> {
        update!(self {
            content: &progress.content,
            events: &progress.events,
        })
        .await?;

        Ok(())
    }
}

async fn finish(
    conversation: &mut Conversation,
    message: &mut Message,
    outcome: laravel::Result<Outcome>,
    progress: Progress,
) -> laravel::Result<()> {
    if let Some(session_id) = &progress.session_id {
        update!(conversation {
            agent_session_id: session_id.clone()
        })
        .await?;
    }

    update!(message {
        content: progress.content_or(outcome?.text),
        events: progress.events,
        status: MessageStatus::Ready,
    })
    .await?;

    Ok(())
}
