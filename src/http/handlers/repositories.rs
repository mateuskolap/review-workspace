use std::path::Path;

use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions;
use crate::git::LocalRepository;
use crate::models::Repository;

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

pub async fn create() -> Page {
    inertia::render("Repositories/Create", props! {})
}

pub async fn store(Valid(form): Valid<RepositoryForm>) -> laravel::Result<Redirect> {
    let local = actions::repositories::locate(&form.path, None).await?;
    ensure_branch(&local, &form.default_branch)?;

    create!(Repository {
        path: local.root.display().to_string(),
        ..form
    })
    .await?;

    Ok(redirect!(index))
}

pub async fn edit(repository: Repository) -> Page {
    let branches = LocalRepository::open(Path::new(&repository.path))
        .map(|local| local.branches)
        .unwrap_or_default();

    inertia::render("Repositories/Edit", props! { repository, branches })
}

pub async fn update(mut repository: Repository, Valid(form): Valid<RepositoryForm>) -> laravel::Result<Redirect> {
    let local = actions::repositories::locate(&form.path, Some(&repository)).await?;
    ensure_branch(&local, &form.default_branch)?;

    update!(repository {
        path: local.root.display().to_string(),
        ..form
    })
    .await?;

    Ok(redirect!(index))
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
