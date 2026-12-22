use laravel::prelude::*;

use super::steps::explanation::OfferedModel;
use crate::actions::rounds;
use crate::models::{EvaluationStatus, Review, RoundStatus};
use crate::requests;

#[laravel::input]
#[validate(anyone)]
pub struct EvaluationRequest {
    #[validate(
        required.message("Escolha o modelo da IA."),
        OfferedModel.message("Escolha um modelo da lista.")
    )]
    pub model: String,
}

/// Asks the AI again whether the latest round has what was asked for before it, with the model the reviewer picked.
pub async fn store(review: Review, Valid(form): Valid<EvaluationRequest>) -> laravel::Result<Redirect> {
    let round = rounds::numbered(&review, None).await?;

    if round.status != RoundStatus::InReview {
        laravel::abort!(409, "Esta rodada não está aberta para revisão.");
    }

    match round.evaluation_status {
        None => laravel::abort!(409, "Esta rodada não tem pedidos anteriores para avaliar."),
        Some(EvaluationStatus::Generating) => laravel::abort!(409, "Os pedidos já estão sendo avaliados."),
        Some(_) => {}
    }

    requests::request(round, &form.model).await?;

    Ok(Redirect::back())
}
