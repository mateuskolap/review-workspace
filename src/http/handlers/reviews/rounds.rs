use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::rounds;
use crate::batch;
use crate::models::{Review, RoundStatus};

/// Opens the next round with what the branch got since the latest one, also when the review was already completed.
pub async fn store(review: Review) -> laravel::Result<Redirect> {
    let round = rounds::numbered(&review, None).await?;

    if !matches!(round.status, RoundStatus::BatchSent | RoundStatus::Closed) {
        laravel::abort!(409, "Feche a rodada atual antes de abrir outra.");
    }

    if batch::is_with_agent(&round).await? {
        laravel::abort!(409, "O agente ainda está trabalhando nesta rodada.");
    }

    if rounds::open_next(&review, &round).await?.is_none() {
        invalid!(round => "A branch não tem commits novos desde esta rodada.");
    }

    Ok(redirect!(super::show, &review))
}
