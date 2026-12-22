use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use self::steps::explanation::OfferedModel;
use crate::actions;
use crate::agents::{Agent, ClaudeCode};
use crate::explanations;
use crate::git::diff;
use crate::models::{Repository, Review, ReviewRound, ReviewStatus, Step};

pub mod adherence;
pub mod batch;
pub mod closure;
pub mod commit_request;
pub mod conventions;
pub mod events;
pub mod messages;
pub mod steps;

#[laravel::query]
pub struct ReviewFilters {
    #[default]
    pub status: ReviewStatus,
}

#[laravel::input]
#[validate(anyone)]
pub struct NewReview {
    #[validate(
        required.message("Escolha um repositório."),
        exists(Repository::id).message("Este repositório não está cadastrado.")
    )]
    pub repository_id: u64,
    #[validate(
        required.message("Escolha a branch base."),
        max_length(255).message("A branch pode ter no máximo :max caracteres.")
    )]
    pub base: String,
    #[validate(
        required.message("Escolha a branch de origem."),
        max_length(255).message("A branch pode ter no máximo :max caracteres.")
    )]
    pub head: String,
    /// The agent's session that made the change; none to go on without it.
    pub session_id: Option<String>,
    /// The model that explains the steps; the agent's default when none.
    #[validate(OfferedModel.message("Escolha um modelo da lista."))]
    pub model: Option<String>,
}

pub async fn index(Query(filters): Query<ReviewFilters>) -> laravel::Result<Page> {
    let reviews = Review::query()
        .filter(Review::status.eq(filters.status))
        .with(Review::repository)
        .with_count(Review::rounds)
        .order_by(Review::created_at.desc())
        .order_by(Review::id.desc())
        .get()
        .await?;

    let progress = actions::reviews::progress(&reviews).await?;

    let open = Review::query()
        .filter(Review::status.eq(ReviewStatus::Open))
        .count()
        .await?;
    let completed = Review::query()
        .filter(Review::status.eq(ReviewStatus::Completed))
        .count()
        .await?;

    Ok(inertia::render(
        "Reviews/Index",
        props! { reviews, progress, filter => filters.status, open, completed },
    ))
}

pub async fn store(Valid(form): Valid<NewReview>) -> laravel::Result<Redirect> {
    let repository = Repository::find_or_fail(form.repository_id).await?;
    let model = form.model.as_deref().unwrap_or(explanations::default_model());
    let review = actions::reviews::open(&repository, &form.base, &form.head, form.session_id.as_deref(), model).await?;

    Ok(redirect!(show, &review))
}

pub async fn show(mut review: Review) -> laravel::Result<Page> {
    review.load(Review::repository).await?;

    let round = review
        .rounds()
        .order_by(ReviewRound::number.desc())
        .first_or_fail()
        .await?;

    let files = diff::files(&round.diff_snapshot);
    let steps = round.steps().order_by(Step::position).get().await?;
    let dependencies = actions::steps::dependencies(&steps).await?;
    let intent = review.intent.clone();
    let adherence = round.adherence.clone();
    let models = ClaudeCode::configured().models();

    Ok(inertia::render(
        "Reviews/Show",
        props! { review, round, files, steps, dependencies, intent, adherence, models },
    ))
}

/// Deletes the review and everything made in it, for good; the repository and the agent's session are never touched.
/// Goes to the list the review was in.
pub async fn destroy(review: Review) -> laravel::Result<Redirect> {
    let status = review.status;
    actions::reviews::delete(review).await?;

    Ok(match status {
        ReviewStatus::Open => redirect!(index),
        ReviewStatus::Completed => redirect!(index).with_query([("status", "completed")]),
    })
}
