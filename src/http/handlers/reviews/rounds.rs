use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::rounds;
use crate::batch;
use crate::models::{Review, RoundStatus, SourceType};

#[laravel::input]
#[validate(anyone)]
pub struct NextRound {
    /// The new version of the change, in a review of a patch. Without a branch to look at, the reviewer brings it.
    pub patch: Option<String>,
}

/// Opens the next round with what the branch got since the latest one, or with what a new patch changed, also when the
/// review was already completed.
pub async fn store(review: Review, Valid(form): Valid<NextRound>) -> laravel::Result<Redirect> {
    let round = rounds::numbered(&review, None).await?;

    if !matches!(round.status, RoundStatus::BatchSent | RoundStatus::Closed) {
        laravel::abort!(409, "Feche a rodada atual antes de abrir outra.");
    }

    if batch::is_with_agent(&round).await? {
        laravel::abort!(409, "O agente ainda está trabalhando nesta rodada.");
    }

    if review.source_type == SourceType::Patch {
        let Some(patch) = form.patch else {
            invalid!(patch => "Escolha um arquivo ou cole o novo patch.");
        };

        if rounds::open_next_patch(&review, &round, &patch).await?.is_none() {
            invalid!(patch => format!(
                "Este patch muda o mesmo que o da rodada {}: não há nada novo para revisar.",
                round.number
            ));
        }
    } else if rounds::open_next(&review, &round).await?.is_none() {
        invalid!(round => "A branch não tem commits novos desde esta rodada.");
    }

    Ok(redirect!(super::show, &review))
}
