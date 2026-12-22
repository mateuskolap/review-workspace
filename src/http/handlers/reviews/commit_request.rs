use laravel::prelude::*;

use super::batch::latest_round;
use crate::batch;
use crate::models::{Review, RoundStatus};

/// Asks the agent to commit what the batch left uncommitted.
pub async fn store(review: Review) -> laravel::Result<Redirect> {
    let round = latest_round(&review).await?;

    if round.status != RoundStatus::BatchSent {
        laravel::abort!(409, "O lote desta rodada ainda não foi enviado.");
    }

    if batch::is_with_agent(&round).await? {
        laravel::abort!(409, "O agente ainda está trabalhando nesta rodada.");
    }

    batch::ask_to_commit(&review, &round).await?;

    Ok(redirect!(super::batch::show, &review))
}
