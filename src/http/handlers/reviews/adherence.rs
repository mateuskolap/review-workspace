use laravel::prelude::*;

use super::steps::explanation::OfferedModel;
use crate::adherence;
use crate::models::{AdherenceStatus, Review, ReviewRound, RoundStatus};

#[laravel::input]
#[validate(anyone)]
pub struct AdherenceRequest {
    #[validate(
        required.message("Escolha o modelo da IA."),
        OfferedModel.message("Escolha um modelo da lista.")
    )]
    pub model: String,
}

/// Asks the AI to compare the latest round with what was asked for, with the model the reviewer picked.
pub async fn store(review: Review, Valid(form): Valid<AdherenceRequest>) -> laravel::Result<Redirect> {
    let round = review
        .rounds()
        .order_by(ReviewRound::number.desc())
        .first_or_fail()
        .await?;

    if round.status != RoundStatus::InReview {
        laravel::abort!(409, "Esta rodada não está aberta para revisão.");
    }

    if round.number > 1 {
        laravel::abort!(
            409,
            "A aderência só é analisada na primeira rodada, que tem a mudança inteira."
        );
    }

    if review.intent.is_none() {
        laravel::abort!(409, "Esta revisão não tem uma sessão do agente com o que foi pedido.");
    }

    if round.adherence_status == Some(AdherenceStatus::Generating) {
        laravel::abort!(409, "A aderência desta rodada já está sendo analisada.");
    }

    adherence::request(round, &form.model).await?;

    Ok(Redirect::back())
}
