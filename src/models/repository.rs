use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::Review;

#[model]
pub struct Repository {
    pub id: u64,
    pub name: String,
    pub path: String,
    pub default_branch: String,
    #[default]
    pub settings: serde_json::Value,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub reviews: HasMany<Review>,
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
