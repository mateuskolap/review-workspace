use std::path::Path;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions;
use crate::git::{LocalRepository, diff};
use crate::models::{Repository, Review, ReviewRound, ReviewStatus, Step};

pub mod events;
pub mod messages;
pub mod steps;

#[laravel::query]
pub struct ReviewFilters {
    #[default]
    pub status: ReviewStatus,
}

#[laravel::query]
pub struct NewReviewQuery {
    /// The repository to review, picked in the form or linked from its row in the repository list.
    pub repository: Option<u64>,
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

pub async fn create(Query(query): Query<NewReviewQuery>) -> laravel::Result<Page> {
    let repositories = Repository::query()
        .order_by(Repository::name)
        .order_by(Repository::id)
        .get()
        .await?;

    let repository = query
        .repository
        .and_then(|id| repositories.iter().find(|repository| repository.id == id))
        .or(repositories.first());

    let local = repository.and_then(|repository| LocalRepository::open(Path::new(&repository.path)).ok());
    let readable = repository.is_none() || local.is_some();
    let (branches, current_branch) =
        local.map_or_else(Default::default, |local| (local.branches, local.current_branch));
    let repository_id = repository.map(|repository| repository.id);

    Ok(inertia::render(
        "Reviews/Create",
        props! { repositories, repository_id, branches, current_branch, readable },
    ))
}

pub async fn store(Valid(form): Valid<NewReview>) -> laravel::Result<Redirect> {
    let repository = Repository::find_or_fail(form.repository_id).await?;
    let review = actions::reviews::open(&repository, &form.base, &form.head).await?;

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

    Ok(inertia::render(
        "Reviews/Show",
        props! { review, round, files, steps, dependencies },
    ))
}
