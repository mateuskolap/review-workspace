use laravel::queue::{Queueable, job};

use crate::models::{Message, ReviewRound, Step};
use crate::{actions, adherence, chat, explanations};

/// Builds the review script of a round from its diff, in the background. Then `model` starts comparing the change with
/// what was asked for, and explaining the script.
#[derive(Queueable)]
pub struct AnalyzeRound {
    pub round: ReviewRound,
    pub model: String,
}

#[job]
impl AnalyzeRound {
    async fn handle(self) -> laravel::Result<()> {
        let round_id = self.round.id;
        actions::rounds::analyze(self.round).await?;

        // The script is ready to review with or without the AI...
        if let Err(error) = adherence::start(round_id, &self.model).await {
            tracing::error!(round = round_id, %error, "the adherence could not start being analyzed");

            let round = ReviewRound::find_or_fail(round_id).await?;
            adherence::fail(round, "A análise não pôde começar.").await?;
        }

        if let Err(error) = explanations::explain_script(round_id, &self.model, 0).await {
            tracing::error!(round = round_id, %error, "the script could not start being explained");
        }

        Ok(())
    }

    async fn failed(self, error: &laravel::Error) -> laravel::Result<()> {
        tracing::error!(round = self.round.id, %error, "the round could not be analyzed");

        actions::rounds::fail_analysis(self.round).await
    }
}

/// Explains a step the reviewer asked about, with the model they picked.
#[derive(Queueable)]
pub struct ExplainStep {
    pub step: Step,
    pub model: String,
}

// The agent has a time limit of its own, and may wait for its turn before it starts...
#[job(timeout = 1.hours())]
impl ExplainStep {
    async fn handle(self) -> laravel::Result<()> {
        explanations::explain(self.step, &self.model).await
    }

    async fn failed(self, error: &laravel::Error) -> laravel::Result<()> {
        tracing::error!(step = self.step.id, %error, "the step could not be explained");

        explanations::fail(self.step, "A explicação foi interrompida antes de terminar.").await
    }
}

/// Explains a step of a script whose turn has come, and goes on to the next one.
#[derive(Queueable)]
pub struct ExplainScript {
    pub step: Step,
    pub model: String,
    /// How many steps right before this one failed.
    pub failures: u32,
}

// As above, the time limit is the agent's own...
#[job(timeout = 1.hours())]
impl ExplainScript {
    async fn handle(self) -> laravel::Result<()> {
        explanations::explain_in_turn(self.step, &self.model, self.failures).await
    }

    async fn failed(self, error: &laravel::Error) -> laravel::Result<()> {
        tracing::error!(step = self.step.id, %error, "the step could not be explained");

        let round_id = self.step.round_id;
        explanations::fail(self.step, "A explicação foi interrompida antes de terminar.").await?;
        explanations::explain_script(round_id, &self.model, self.failures + 1).await
    }
}

/// Answers a question of the reviewer in a chat, writing the answer into `message` as it comes.
#[derive(Queueable)]
pub struct AnswerMessage {
    pub message: Message,
}

// As above, the time limit is the agent's own...
#[job(timeout = 1.hours())]
impl AnswerMessage {
    async fn handle(self) -> laravel::Result<()> {
        chat::answer(self.message).await
    }

    async fn failed(self, error: &laravel::Error) -> laravel::Result<()> {
        tracing::error!(message = self.message.id, %error, "the question could not be answered");

        chat::fail(self.message, "A resposta foi interrompida antes de terminar.").await
    }
}

/// Compares a round's change with what was asked for.
#[derive(Queueable)]
pub struct AnalyzeAdherence {
    pub round: ReviewRound,
    pub model: String,
}

// As in the chats, the time limit is the agent's own...
#[job(timeout = 1.hours())]
impl AnalyzeAdherence {
    async fn handle(self) -> laravel::Result<()> {
        adherence::analyze(self.round, &self.model).await
    }

    async fn failed(self, error: &laravel::Error) -> laravel::Result<()> {
        tracing::error!(round = self.round.id, %error, "the adherence could not be analyzed");

        adherence::fail(self.round, "A análise foi interrompida antes de terminar.").await
    }
}
