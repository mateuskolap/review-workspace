use std::path::PathBuf;

use laravel::prelude::*;
use laravel::task;
use serde::Serialize;

use crate::conventions::{self, Document};
use crate::git::CommitFiles;
use crate::models::{Repository, Review, ReviewRound};

/// A document of the reviewed repository, and whether the agent that made the change had loaded it.
#[derive(Serialize)]
pub struct Convention {
    #[serde(flatten)]
    pub document: Document,
    /// None when nothing says it: the review has no session, or the document is not a skill.
    pub loaded_by_agent: Option<bool>,
}

/// The conventions of the reviewed repository, as they are in the commit under review.
pub async fn index(review: Review) -> laravel::Result<Json<Vec<Convention>>> {
    let repository = Repository::find_or_fail(review.repository_id).await?;
    let round = review
        .rounds()
        .order_by(ReviewRound::number.desc())
        .first_or_fail()
        .await?;

    let (Some(base), Some(head)) = (round.base_ref, round.head_ref) else {
        laravel::abort!(409, "Esta revisão não tem um commit de onde ler as convenções.");
    };

    let root = PathBuf::from(repository.path);
    let documents = task::spawn_blocking(move || {
        CommitFiles::open(&root, &base, &head)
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
