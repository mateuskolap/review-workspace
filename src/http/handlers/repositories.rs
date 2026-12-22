use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{Sometimes, invalid};

use crate::actions;
use crate::git::LocalRepository;
use crate::models::{Repository, RepositorySettings};

#[laravel::input(fills = Repository)]
#[validate(anyone)]
pub struct RepositoryForm {
    #[validate(
        required.message("Informe o caminho do repositório."),
        max_length(4096).message("O caminho pode ter no máximo :max caracteres.")
    )]
    pub path: String,
    #[validate(
        required.message("Informe um nome para o repositório."),
        max_length(255).message("O nome pode ter no máximo :max caracteres.")
    )]
    pub name: String,
    #[validate(
        required.message("Escolha a branch padrão."),
        max_length(255).message("A branch pode ter no máximo :max caracteres.")
    )]
    pub default_branch: String,
    /// Kept as they are when the form leaves them out, as the one that registers does.
    pub settings: Sometimes<RepositorySettings>,
}

#[laravel::query]
pub struct HistorySearch {
    pub q: Option<String>,
}

pub async fn index() -> laravel::Result<Page> {
    let repositories = Repository::query()
        .with_count(Repository::reviews)
        .order_by(Repository::name)
        .order_by(Repository::id)
        .get()
        .await?;

    Ok(inertia::render("Repositories/Index", props! { repositories }))
}

/// What was done in the repository so far: its reviews, or only the ones where the text searched for shows up.
pub async fn show(repository: Repository, Query(search): Query<HistorySearch>) -> laravel::Result<Page> {
    let query = search
        .q
        .map(|query| query.trim().to_owned())
        .filter(|query| !query.is_empty());
    let entries = actions::history::of(&repository, query.as_deref()).await?;

    Ok(inertia::render(
        "Repositories/Show",
        props! { repository, entries, query },
    ))
}

pub async fn store(Valid(form): Valid<RepositoryForm>) -> laravel::Result<Redirect> {
    let local = actions::repositories::locate(&form.path, None).await?;
    ensure_branch(&local, &form.default_branch)?;

    create!(Repository {
        path: local.root.display().to_string(),
        ..form
    })
    .await?;

    // Back to the page the dialog was opened on, such as the one under the new review dialog when there was no repository yet.
    Ok(Redirect::back())
}

pub async fn update(mut repository: Repository, Valid(form): Valid<RepositoryForm>) -> laravel::Result<Redirect> {
    let local = actions::repositories::locate(&form.path, Some(&repository)).await?;
    ensure_branch(&local, &form.default_branch)?;

    update!(repository {
        path: local.root.display().to_string(),
        ..form
    })
    .await?;

    Ok(Redirect::back())
}

/// Removes the repository and its reviews from the panel; its folder on disk is never touched.
pub async fn destroy(repository: Repository) -> laravel::Result<Redirect> {
    repository.delete().await?;

    Ok(redirect!(index))
}

fn ensure_branch(local: &LocalRepository, branch: &str) -> laravel::Result<()> {
    if !local.has_branch(branch) {
        invalid!(default_branch => format!("A branch {branch} não existe neste repositório."));
    }

    Ok(())
}
