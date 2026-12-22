use laravel::prelude::*;

use super::batch::latest_round;
use crate::batch;
use crate::models::{Review, RoundStatus};

/// Closes the latest round when there is nothing in it to ask the agent for.
pub async fn store(review: Review) -> laravel::Result<Redirect> {
    let round = latest_round(&review).await?;

    if round.status != RoundStatus::InReview {
        laravel::abort!(409, "Esta rodada não está aberta para revisão.");
    }

    batch::close(round).await?;

    Ok(redirect!(super::batch::show, &review))
}
