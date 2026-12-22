use laravel::db;
use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::Review;

#[model]
pub struct Repository {
    pub id: u64,
    pub name: String,
    pub path: String,
    pub default_branch: String,
    #[default]
    pub settings: RepositorySettings,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub reviews: HasMany<Review>,
}

/// How large a round of the repository may be before the panel offers to divide it.
#[laravel::input]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, db::Json)]
#[serde(default)]
pub struct RepositorySettings {
    /// Counting only the steps with something to review.
    #[validate(
        min_value(1).message("O limite deve ser de pelo menos 1 passo."),
        max_value(1000).message("O limite pode ser de no máximo :max passos.")
    )]
    pub max_steps: u32,
    #[validate(
        min_value(1).message("O limite deve ser de pelo menos 1 minuto."),
        max_value(1000).message("O limite pode ser de no máximo :max minutos.")
    )]
    pub max_minutes: u32,
}

impl Default for RepositorySettings {
    fn default() -> Self {
        Self {
            max_steps: 40,
            max_minutes: 60,
        }
    }
}

#[factory(Repository)]
pub struct RepositoryFactory;

impl RepositoryFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Repository> {
        let name = fake.unique().slug();

        create!(Repository {
            path: format!("/srv/repositories/{name}"),
            name,
            default_branch: "main",
        })
    }
}
