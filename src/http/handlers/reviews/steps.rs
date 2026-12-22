use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::agents::{Agent, ClaudeCode};
use crate::models::{ChangeRequest, ConventionFinding, Review, ReviewRound, RoundStatus, Step};
use crate::{actions, chat, parts};

pub mod decision;
pub mod explanation;
pub mod messages;
pub mod time;

pub async fn show(mut review: Review, step: Step, request: Request) -> laravel::Result<Page> {
    let mut round = round_of(&review, &step).await?;

    // A page in another tab reads itself again when something changes, which doesn't mean the reviewer went there...
    if request.header("x-inertia-partial-data").is_none() {
        actions::rounds::remember_step(&mut round, &step).await?;
    }

    review.load(Review::repository).await?;

    let rounds = actions::rounds::summaries(review.id).await?;
    let steps = round.steps().order_by(Step::position).get().await?;
    let parts = parts::of(&round).await?;
    let change_request = step
        .change_requests()
        .order_by(ChangeRequest::id.desc())
        .first()
        .await?;
    let dependencies = actions::steps::dependencies(&steps).await?;
    let (callers, callees) = actions::steps::links(&step).await?;
    let diff = step.diff.clone();
    let files = actions::steps::file_views(&step, &round, &review.repository).await?;
    let explanation = step.explanation.clone();
    let convention_findings = step.convention_findings().order_by(ConventionFinding::id).get().await?;
    let step_messages = chat::messages(&review, Some(&step)).await?;
    let review_messages = chat::messages(&review, None).await?;
    let models = ClaudeCode::configured().models();

    Ok(inertia::render(
        "Steps/Show",
        props! {
            review, round, rounds, steps, parts, dependencies, step, diff, files, explanation, convention_findings,
            models, change_request, callers, callees, step_messages, review_messages
        },
    ))
}

/// The round a step belongs to, which must be one of the review in the URL.
pub(super) async fn round_of(review: &Review, step: &Step) -> laravel::Result<ReviewRound> {
    let round = ReviewRound::find_or_fail(step.round_id).await?;

    laravel::abort_if(round.review_id != review.id, 404)?;

    Ok(round)
}

/// Decisions and time only change while the round is open for review.
async fn open_round_of(review: &Review, step: &Step) -> laravel::Result<ReviewRound> {
    let round = round_of(review, step).await?;

    if round.status != RoundStatus::InReview {
        laravel::abort!(409, "Esta rodada não está aberta para revisão.");
    }

    Ok(round)
}
