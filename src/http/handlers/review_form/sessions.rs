use std::path::Path;

use laravel::prelude::*;

use crate::git::Change;
use crate::models::Repository;
use crate::sessions::{self, Candidates};

#[laravel::query]
pub struct SessionsQuery {
    pub repository: Option<u64>,
    #[default]
    pub base: String,
    #[default]
    pub head: String,
}

/// The agent's sessions that could have made the change the form is about to open a review of. Branches that can't be
/// compared, or have nothing to review, have none: opening the review says what is wrong with them.
pub async fn index(Query(query): Query<SessionsQuery>) -> laravel::Result<Json<Candidates>> {
    let repository = Repository::find_or_fail(query.repository.unwrap_or_default()).await?;

    let Ok(change) = Change::between_branches(Path::new(&repository.path), &query.base, &query.head).await else {
        return Ok(Json(Candidates::default()));
    };

    if change.files.is_empty() {
        return Ok(Json(Candidates::default()));
    }

    Ok(Json(
        sessions::candidates(&repository, Some(&query.head), change).await?,
    ))
}
