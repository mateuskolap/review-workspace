use laravel::queue::{Queueable, job};

use crate::models::{ReviewRound, Step};
use crate::{actions, explanations};

/// Builds the review script of a round from its diff, in the background.
#[derive(Queueable)]
pub struct AnalyzeRound {
    pub round: ReviewRound,
}

#[job]
impl AnalyzeRound {
    async fn handle(self) -> laravel::Result<()> {
        actions::rounds::analyze(self.round).await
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

#[job]
impl ExplainStep {
    async fn handle(self) -> laravel::Result<()> {
        explanations::explain(self.step, &self.model).await
    }

    async fn failed(self, error: &laravel::Error) -> laravel::Result<()> {
        tracing::error!(step = self.step.id, %error, "the step could not be explained");

        explanations::fail(self.step, "A explicação foi interrompida antes de terminar.").await
    }
}
