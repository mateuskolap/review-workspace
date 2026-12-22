use std::path::PathBuf;

use laravel::prelude::*;
use laravel::task;
use serde::Serialize;

use crate::conventions::{self, Document};
use crate::models::{Repository, Review, ReviewRound};

/// A document of the reviewed repository, and whether the agent that made the change had loaded it.
#[derive(Serialize)]
pub struct Convention {
    #[serde(flatten)]
    pub document: Document,
    /// None when nothing says it: the review has no session, or the document is not a skill.
    pub loaded_by_agent: Option<bool>,
}

/// The conventions of the reviewed repository, as they are in the commit under review, or in the default branch
/// when the review is of a patch.
pub async fn index(review: Review) -> laravel::Result<Json<Vec<Convention>>> {
    let repository = Repository::find_or_fail(review.repository_id).await?;
    let round = review
        .rounds()
        .order_by(ReviewRound::number.desc())
        .first_or_fail()
        .await?;

    let root = PathBuf::from(&repository.path);
    let documents = task::spawn_blocking(move || {
        conventions::files_of(&root, round.commits(), &repository.default_branch)
            .ok()
            .map(|files| conventions::read(&files))
    })
    .await?;

    let Some(documents) = documents else {
        laravel::abort!(409, "Não foi possível ler o repositório.");
    };

    let loaded = review.intent.as_ref().map(|intent| intent.skills.as_slice());

    Ok(Json(
        documents
            .into_iter()
            .map(|document| Convention {
                loaded_by_agent: loaded.and_then(|skills| document.is_loaded(skills)),
                document,
            })
            .collect(),
    ))
}
