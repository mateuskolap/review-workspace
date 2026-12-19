use laravel::prelude::*;
use serde::Serialize;

use crate::actions;
use crate::models::Repository;

#[laravel::query]
pub struct InspectionQuery {
    #[default]
    pub path: String,
    /// The repository being edited, which may keep its own path.
    pub repository: Option<u64>,
}

/// The suggestions the repository form fills in once the reviewer types a path.
#[derive(Serialize)]
pub struct Inspection {
    pub path: String,
    pub name: String,
    pub default_branch: Option<String>,
    pub branches: Vec<String>,
}

pub async fn show(Query(query): Query<InspectionQuery>) -> laravel::Result<Json<Inspection>> {
    let registered = match query.repository {
        Some(id) => Repository::find(id).await?,
        None => None,
    };

    let local = actions::repositories::locate(&query.path, registered.as_ref()).await?;

    Ok(Json(Inspection {
        path: local.root.display().to_string(),
        name: local.name(),
        default_branch: local.default_branch,
        branches: local.branches,
    }))
}
