use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use super::PickedRound;
use super::steps::explanation::OfferedModel;
use crate::actions::rounds;
use crate::agents::{Agent, ClaudeCode};
use crate::batch::{self, Destination};
use crate::models::{Delivery, DeliveryKind, DeliveryStatus, Repository, Review, ReviewRound, RoundStatus, Step};
use crate::{parts, requests};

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

/// The end of a round: what was decided, the batch to send, and what the agent did with it.
pub async fn show(mut review: Review, Query(picked): Query<PickedRound>) -> laravel::Result<Page> {
    review.load(Review::repository).await?;

    let round = rounds::numbered(&review, picked.round).await?;
    let steps = round.steps().order_by(Step::position).get().await?;
    let is_large = parts::is_large(&round, &steps, &review.repository.settings);
    let requests = requests::of_batch(&round).await?;
    let asked = requests::around(&round).await?;
    let destination = Destination::of(&review, &review.repository).await;
    let deliveries = round.deliveries().order_by(Delivery::id).get().await?;

    // Sending it again starts from what the reviewer had sent...
    let body = match deliveries.iter().rfind(|delivery| delivery.kind == DeliveryKind::Batch) {
        Some(last) => last.body.clone(),
        None => batch::compose(&round, &requests, destination.as_ref()),
    };
    let has_news = rounds::has_news(&review, &review.repository, &round);
    let rounds = rounds::summaries(review.id).await?;
    let claude = ClaudeCode::configured();
    let (agent, models) = (claude.name(), claude.models());

    Ok(inertia::render(
        "Reviews/Batch",
        props! {
            review, round, rounds, steps, is_large, requests, asked, destination, body, deliveries, agent, models,
            has_news
        },
    ))
}

/// Sends the round's requests to the agent, or records that the reviewer did.
pub async fn store(review: Review, Valid(form): Valid<Batch>) -> laravel::Result<Redirect> {
    let round = rounds::numbered(&review, None).await?;

    let can_send = match round.status {
        RoundStatus::InReview => true,
        RoundStatus::BatchSent => did_nothing(&review, &round).await?,
        _ => false,
    };

    if !can_send {
        laravel::abort!(409, "Esta rodada não está aberta para revisão.");
    }

    let by_hand = form.by_hand.unwrap_or(false);
    let number = round.number;
    batch::send(&review, round, form.body.trim(), form.model.as_deref(), by_hand).await?;

    Ok(page_of(&review, number))
}

/// The page of the round's end. It names the round, so the next one doesn't take its place while the reviewer reads.
pub(super) fn page_of(review: &Review, number: u32) -> Redirect {
    redirect!(show, review).with_query([("round", number)])
}

/// Whether the batch can go again: the agent failed, or ended without a commit for the next round to show.
async fn did_nothing(review: &Review, round: &ReviewRound) -> laravel::Result<bool> {
    let last = round
        .deliveries()
        .filter(Delivery::kind.eq(DeliveryKind::Batch))
        .order_by(Delivery::id.desc())
        .first()
        .await?;

    match last.map(|delivery| delivery.status) {
        Some(DeliveryStatus::Failed) => Ok(true),
        Some(DeliveryStatus::Done) => {
            let repository = Repository::find_or_fail(review.repository_id).await?;

            Ok(!rounds::has_news(review, &repository, round))
        }
        _ => Ok(false),
    }
}
