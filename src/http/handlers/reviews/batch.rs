use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use super::steps::explanation::OfferedModel;
use crate::agents::{Agent, ClaudeCode};
use crate::batch::{self, Destination};
use crate::models::{Delivery, DeliveryKind, DeliveryStatus, Review, ReviewRound, RoundStatus, Step};

#[laravel::input]
#[validate(anyone)]
pub struct Batch {
    #[validate(
        required.message("O lote está vazio."),
        max_length(200000).message("O lote pode ter no máximo :max caracteres.")
    )]
    pub body: String,
    /// The model that applies it; the agent's own choice when none.
    #[validate(OfferedModel.message("Escolha um modelo da lista."))]
    pub model: Option<String>,
    /// The reviewer copied the batch and takes it to the agent themselves.
    pub by_hand: Option<bool>,
}

/// The end of the latest round: what was decided, the batch to send, and what the agent did with it.
pub async fn show(mut review: Review) -> laravel::Result<Page> {
    review.load(Review::repository).await?;

    let round = latest_round(&review).await?;
    let steps = round.steps().order_by(Step::position).get().await?;
    let requests = batch::requests(&round).await?;
    let destination = Destination::of(&review, &review.repository).await;
    let deliveries = round.deliveries().order_by(Delivery::id).get().await?;

    // Sending it again starts from what the reviewer had sent...
    let body = match deliveries.iter().rfind(|delivery| delivery.kind == DeliveryKind::Batch) {
        Some(last) => last.body.clone(),
        None => batch::compose(&round, &requests, &destination),
    };
    let requests: Vec<_> = requests.into_iter().map(|(_, request)| request).collect();
    let claude = ClaudeCode::configured();
    let (agent, models) = (claude.name(), claude.models());

    Ok(inertia::render(
        "Reviews/Batch",
        props! { review, round, steps, requests, destination, body, deliveries, agent, models },
    ))
}

/// Sends the round's requests to the agent, or records that the reviewer did.
pub async fn store(review: Review, Valid(form): Valid<Batch>) -> laravel::Result<Redirect> {
    let round = latest_round(&review).await?;

    let can_send = match round.status {
        RoundStatus::InReview => true,
        RoundStatus::BatchSent => last_batch_failed(&round).await?,
        _ => false,
    };

    if !can_send {
        laravel::abort!(409, "Esta rodada não está aberta para revisão.");
    }

    let by_hand = form.by_hand.unwrap_or(false);
    batch::send(&review, round, form.body.trim(), form.model.as_deref(), by_hand).await?;

    Ok(redirect!(show, &review))
}

pub(super) async fn latest_round(review: &Review) -> laravel::Result<ReviewRound> {
    review
        .rounds()
        .order_by(ReviewRound::number.desc())
        .first_or_fail()
        .await
}

async fn last_batch_failed(round: &ReviewRound) -> laravel::Result<bool> {
    let last = round
        .deliveries()
        .filter(Delivery::kind.eq(DeliveryKind::Batch))
        .order_by(Delivery::id.desc())
        .first()
        .await?;

    Ok(last.is_some_and(|delivery| delivery.status == DeliveryStatus::Failed))
}
