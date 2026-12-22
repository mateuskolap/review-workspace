use laravel::model::update;
use laravel::prelude::*;

use super::steps::round_of;
use crate::actions::rounds;
use crate::batch;
use crate::models::{ChangeRequest, EvaluationStatus, RequestStatus, Review, RoundStatus, Step};

#[laravel::input]
#[validate(anyone)]
pub struct Ruling {
    #[validate(one_of([RequestStatus::Addressed, RequestStatus::NotAddressed, RequestStatus::Dismissed])
        .message("Esta situação não vale para um pedido."))]
    pub status: RequestStatus,
}

/// The reviewer's last word on a request the agent already got: met, still owed, or no longer wanted.
pub async fn update(
    review: Review,
    mut change_request: ChangeRequest,
    Valid(form): Valid<Ruling>,
) -> laravel::Result<Redirect> {
    let step = Step::find_or_fail(change_request.step_id).await?;
    let made_in = round_of(&review, &step).await?;
    let round = rounds::numbered(&review, None).await?;

    let is_current = made_in.id == round.id || change_request.evaluated_in_round_id == Some(round.id);
    let is_open = matches!(round.status, RoundStatus::InReview | RoundStatus::BatchSent);

    if !is_open || !is_current || change_request.status == RequestStatus::Pending {
        laravel::abort!(409, "Este pedido não está em avaliação.");
    }

    if round.evaluation_status == Some(EvaluationStatus::Generating) {
        laravel::abort!(409, "Os pedidos ainda estão sendo avaliados.");
    }

    if batch::is_with_agent(&round).await? {
        laravel::abort!(409, "O agente ainda está trabalhando nesta rodada.");
    }

    update!(change_request { status: form.status }).await?;

    Ok(Redirect::back())
}
