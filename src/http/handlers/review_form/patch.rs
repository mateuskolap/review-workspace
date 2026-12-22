use laravel::prelude::*;
use serde::Serialize;

use crate::actions;
use crate::git::Change;
use crate::models::Repository;
use crate::sessions::{self, Candidates};

#[laravel::input]
#[validate(anyone)]
pub struct PatchInput {
    #[validate(
        required.message("Escolha um repositório."),
        exists(Repository::id).message("Este repositório não está cadastrado.")
    )]
    pub repository_id: u64,
    #[validate(required.message("Escolha um arquivo ou cole o patch."))]
    pub patch: String,
}

/// What the form learns from a patch before opening its review.
#[derive(Serialize)]
pub struct PatchSummary {
    /// The first line of the commit's message, to suggest as the review's name; none when the patch has no commit.
    pub subject: Option<String>,
    /// The files it changes.
    pub files: Vec<String>,
    /// The agent's sessions that could have made the change.
    #[serde(flatten)]
    pub candidates: Candidates,
}

/// Reads the patch the reviewer brought, without keeping it.
pub async fn store(Valid(form): Valid<PatchInput>) -> laravel::Result<Json<PatchSummary>> {
    let repository = Repository::find_or_fail(form.repository_id).await?;
    let patch = actions::reviews::read_patch(&form.patch).await?;
    let change = Change::in_patch(&patch);

    Ok(Json(PatchSummary {
        files: change.files.clone(),
        candidates: sessions::candidates(&repository, None, change).await?,
        subject: patch.subject,
    }))
}
