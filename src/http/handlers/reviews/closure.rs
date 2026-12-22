use laravel::prelude::*;

use super::batch::page_of;
use crate::actions::rounds;
use crate::batch;
use crate::models::{Review, ReviewStatus, RoundStatus};

/// Completes the review from its latest round, when there is nothing left to ask the agent for.
pub async fn store(review: Review) -> laravel::Result<Redirect> {
    let round = rounds::numbered(&review, None).await?;

    if review.status == ReviewStatus::Completed {
        laravel::abort!(409, "Esta revisão já foi concluída.");
    }

    if matches!(round.status, RoundStatus::Analyzing | RoundStatus::Failed) {
        laravel::abort!(409, "Esta rodada não está aberta para revisão.");
    }

    if batch::is_with_agent(&round).await? {
        laravel::abort!(409, "O agente ainda está trabalhando nesta rodada.");
    }

    let number = round.number;
    batch::complete(review.clone(), round).await?;

    Ok(page_of(&review, number))
}
