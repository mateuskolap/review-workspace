use std::path::Path;

use laravel::validation::invalid;

use crate::git::{LocalRepository, OpenError};
use crate::models::Repository;

/// Opens the repository at `path` for registering, rejecting it as a `path` validation error when the
/// folder isn't a repository's root or another registered repository already uses it.
pub async fn locate(path: &str, registered: Option<&Repository>) -> laravel::Result<LocalRepository> {
    let local = match LocalRepository::open(Path::new(path)) {
        Ok(local) => local,
        Err(error) => invalid!(path => describe(&error)),
    };

    let mut taken = Repository::query().filter(Repository::path.eq(local.root.display().to_string()));

    if let Some(repository) = registered {
        taken = taken.filter(Repository::id.ne(repository.id));
    }

    if taken.exists().await? {
        invalid!(path => "Este repositório já está cadastrado.");
    }

    Ok(local)
}

fn describe(error: &OpenError) -> String {
    match error {
        OpenError::Relative => "O caminho precisa ser absoluto, como /home/você/projeto.".to_owned(),
        OpenError::Missing => "Esta pasta não existe.".to_owned(),
        OpenError::NotDirectory => "Este caminho não é uma pasta.".to_owned(),
        OpenError::NotRepository => "Esta pasta não é um repositório git.".to_owned(),
        OpenError::Nested(root) => format!(
            "Esta pasta fica dentro do repositório em {}. Informe a raiz do repositório.",
            root.display()
        ),
        OpenError::Bare => "Este repositório não tem working tree (é um repositório bare).".to_owned(),
        OpenError::Unreadable(_) => "Não foi possível ler este repositório.".to_owned(),
    }
}
