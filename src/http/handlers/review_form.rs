use std::path::Path;

use laravel::prelude::*;
use serde::Serialize;

use crate::agents::{Agent, ClaudeCode, Model};
use crate::git::LocalRepository;
use crate::models::Repository;

pub mod patch;
pub mod sessions;

#[laravel::query]
pub struct ReviewFormQuery {
    /// The repository to review, picked in the form or linked from its row in the repository list.
    pub repository: Option<u64>,
}

/// What the new review dialog offers: the repositories, and the branches of the chosen one.
#[derive(Serialize)]
pub struct ReviewForm {
    pub repositories: Vec<Repository>,
    pub repository_id: Option<u64>,
    pub branches: Vec<String>,
    pub current_branch: Option<String>,
    /// False when the chosen repository's folder can't be read, such as one that moved.
    pub readable: bool,
    /// The models that can explain the steps, the agent's default first.
    pub models: &'static [Model],
}

pub async fn show(Query(query): Query<ReviewFormQuery>) -> laravel::Result<Json<ReviewForm>> {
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

    Ok(Json(ReviewForm {
        repositories: repositories.into_iter().collect(),
        repository_id,
        branches,
        current_branch,
        readable,
        models: ClaudeCode::configured().models(),
    }))
}
