use laravel::db;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Repository, ReviewRound};

#[model]
pub struct Review {
    pub id: u64,
    pub repository_id: u64,
    pub source_type: SourceType,
    pub source: Source,
    #[default]
    pub status: ReviewStatus,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub repository: BelongsTo<Repository>,
    #[has_many]
    pub rounds: HasMany<ReviewRound>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SourceType {
    Branches,
    Patch,
    GithubPr,
}

/// Where the reviewed change comes from, with the details its source type needs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, db::Json)]
#[serde(untagged)]
pub enum Source {
    /// The change on `head` since it diverged from `base`.
    Branches { base: String, head: String },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ReviewStatus {
    #[default]
    Open,
    Completed,
}

#[factory(Review)]
pub struct ReviewFactory;

impl ReviewFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Review> {
        let source = Source::Branches {
            base: "main".to_owned(),
            head: "feature".to_owned(),
        };

        create!(Review {
            repository: Repository::factory(),
            source_type: SourceType::Branches,
            source,
        })
    }
}
