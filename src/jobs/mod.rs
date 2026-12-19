use laravel::queue::{Queueable, job};

use crate::actions;
use crate::models::ReviewRound;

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
