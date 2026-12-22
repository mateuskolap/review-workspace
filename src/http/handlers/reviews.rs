use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use self::steps::explanation::OfferedModel;
use crate::agents::{Agent, ClaudeCode};
use crate::explanations;
use crate::git::diff;
use crate::models::{Repository, Review, ReviewStatus, RoundStatus, SourceType, Step};
use crate::{actions, batch as deliveries, parts, requests};

pub mod adherence;
pub mod batch;
pub mod change_requests;
pub mod closure;
pub mod commit_request;
pub mod conventions;
pub mod evaluation;
pub mod events;
pub mod messages;
pub mod part_titles;
pub mod rounds;
pub mod split;
pub mod steps;

#[laravel::query]
pub struct ReviewFilters {
    #[default]
    pub status: ReviewStatus,
}

/// Which of the review's rounds a page shows; the latest when none.
#[laravel::query]
pub struct PickedRound {
    pub round: Option<u32>,
}

#[laravel::input]
#[validate(anyone)]
pub struct NewReview {
    #[validate(
        required.message("Escolha um repositório."),
        exists(Repository::id).message("Este repositório não está cadastrado.")
    )]
    pub repository_id: u64,
    /// Two branches when none.
    #[validate(one_of([SourceType::Branches, SourceType::Patch]))]
    pub source_type: Option<SourceType>,
    #[validate(
        required_unless(source_type, SourceType::Patch).message("Escolha a branch base."),
        max_length(255).message("A branch pode ter no máximo :max caracteres.")
    )]
    pub base: Option<String>,
    #[validate(
        required_unless(source_type, SourceType::Patch).message("Escolha a branch de origem."),
        max_length(255).message("A branch pode ter no máximo :max caracteres.")
    )]
    pub head: Option<String>,
    /// The text of the `.patch` file.
    #[validate(required_if(source_type, SourceType::Patch).message("Escolha um arquivo ou cole o patch."))]
    pub patch: Option<String>,
    /// What a review of a patch is called.
    #[validate(
        required_if(source_type, SourceType::Patch).message("Dê um nome à revisão."),
        max_length(255).message("O nome pode ter no máximo :max caracteres.")
    )]
    pub name: Option<String>,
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
    let session_id = form.session_id.as_deref();
    let review = match form.source_type {
        Some(SourceType::Patch) => {
            let (patch, name) = (form.patch.unwrap_or_default(), form.name.unwrap_or_default());

            actions::reviews::open_patch(&repository, &patch, &name, session_id, model).await?
        }
        _ => {
            let (base, head) = (form.base.unwrap_or_default(), form.head.unwrap_or_default());

            actions::reviews::open(&repository, &base, &head, session_id, model).await?
        }
    };

    Ok(redirect!(show, &review))
}

pub async fn show(mut review: Review, Query(picked): Query<PickedRound>) -> laravel::Result<Page> {
    review.load(Review::repository).await?;

    let round = actions::rounds::numbered(&review, picked.round).await?;
    let rounds = actions::rounds::summaries(review.id).await?;
    let requests = requests::followed_in(&round).await?;

    let files = diff::files(&round.diff_snapshot);
    let steps = round.steps().order_by(Step::position).get().await?;
    let dependencies = actions::steps::dependencies(&steps).await?;
    let limits = &review.repository.settings;
    let proposal = match round.status {
        RoundStatus::InReview => parts::propose(&round, &steps, &dependencies, limits),
        _ => None,
    };
    let parts = parts::of(&round).await?;
    let intent = review.intent.clone();
    let adherence = round.adherence.clone();
    let models = ClaudeCode::configured().models();
    // Another round only follows the latest one, once it is over and the branch went on...
    let is_over = rounds.last().is_some_and(|latest| latest.id == round.id)
        && matches!(round.status, RoundStatus::BatchSent | RoundStatus::Closed)
        && !deliveries::is_with_agent(&round).await?;
    let has_news = is_over && actions::rounds::has_news(&review, &review.repository, &round);

    Ok(inertia::render(
        "Reviews/Show",
        props! {
            review, round, rounds, requests, files, steps, dependencies, proposal, parts, intent, adherence,
            models, has_news
        },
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
