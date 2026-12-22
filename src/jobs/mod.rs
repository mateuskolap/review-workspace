use laravel::queue::{Queueable, job};

use crate::models::{Delivery, Message, ReviewRound, Step};
use crate::{actions, adherence, batch, chat, explanations, parts, requests};

/// Builds the review script of a round from its diff, in the background. Then `model` starts comparing the change with
/// what was asked for: in the agent's session, for the first round, or in the last batch, for the ones after it. The
/// steps wait for the reviewer to ask about them.
#[derive(Queueable)]
pub struct AnalyzeRound {
    pub round: ReviewRound,
    pub model: String,
}

#[job]
impl AnalyzeRound {
    async fn handle(self) -> laravel::Result<()> {
        let (round_id, number) = (self.round.id, self.round.number);
        actions::rounds::analyze(self.round).await?;

        if number > 1 {
            if let Err(error) = requests::start(round_id, &self.model).await {
                tracing::error!(round = round_id, %error, "the requests could not start being evaluated");

                let round = ReviewRound::find_or_fail(round_id).await?;
                requests::fail(round, "A avaliação não pôde começar.").await?;
            }

            return Ok(());
        }

        // The script is ready to review with or without the AI...
        if let Err(error) = adherence::start(round_id, &self.model).await {
            tracing::error!(round = round_id, %error, "the adherence could not start being analyzed");

            let round = ReviewRound::find_or_fail(round_id).await?;
            adherence::fail(round, "A análise não pôde começar.").await?;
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

/// Checks whether a round has what was asked for in the ones before it.
#[derive(Queueable)]
pub struct EvaluateRequests {
    pub round: ReviewRound,
    pub model: String,
}

// As above, the time limit is the agent's own...
#[job(timeout = 1.hours())]
impl EvaluateRequests {
    async fn handle(self) -> laravel::Result<()> {
        requests::evaluate(self.round, &self.model).await
    }

    async fn failed(self, error: &laravel::Error) -> laravel::Result<()> {
        tracing::error!(round = self.round.id, %error, "the requests could not be evaluated");

        requests::fail(self.round, "A avaliação foi interrompida antes de terminar.").await
    }
}

/// Names the parts of a round the reviewer divided.
#[derive(Queueable)]
pub struct TitleParts {
    pub round: ReviewRound,
    pub model: String,
}

// As above, the time limit is the agent's own...
#[job(timeout = 1.hours())]
impl TitleParts {
    async fn handle(self) -> laravel::Result<()> {
        parts::title(self.round, &self.model).await
    }

    async fn failed(self, error: &laravel::Error) -> laravel::Result<()> {
        tracing::error!(round = self.round.id, %error, "the parts could not be named");

        let parts = parts::of(&self.round).await?;
        parts::fail(&parts, "A geração dos títulos foi interrompida antes de terminar.").await
    }
}

/// Hands a round's batch, or the request to commit what it left, to the agent's own session.
#[derive(Queueable)]
pub struct Deliver {
    pub delivery: Delivery,
}

// Longer than the most a batch may take, plus the wait for its turn...
#[job(timeout = 3.hours())]
impl Deliver {
    async fn handle(self) -> laravel::Result<()> {
        batch::deliver(self.delivery).await
    }

    async fn failed(self, error: &laravel::Error) -> laravel::Result<()> {
        tracing::error!(delivery = self.delivery.id, %error, "the agent's work was interrupted");

        batch::fail(self.delivery, "O agente foi interrompido antes de terminar.").await
    }
}
