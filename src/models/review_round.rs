use laravel::db::Json;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Review, Step};

#[model]
pub struct ReviewRound {
    pub id: u64,
    pub review_id: u64,
    pub number: u32,
    pub base_ref: Option<String>,
    pub head_ref: Option<String>,
    /// The round's whole diff, which can be large; pages read it through the files it lists...
    #[serde(skip)]
    pub diff_snapshot: String,
    #[default]
    pub uncommitted_files: Json<Vec<String>>,
    pub status: RoundStatus,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub review: BelongsTo<Review>,
    #[has_many(foreign_key = "round_id")]
    pub steps: HasMany<Step>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RoundStatus {
    Analyzing,
    InReview,
    BatchSent,
    Closed,
    /// The analysis could not read the change, so the round has no script.
    Failed,
}

#[factory(ReviewRound)]
pub struct ReviewRoundFactory;

impl ReviewRoundFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<ReviewRound> {
        create!(ReviewRound {
            review: Review::factory(),
            number: 1u32,
            base_ref: "0000000000000000000000000000000000000000",
            head_ref: "1111111111111111111111111111111111111111",
            diff_snapshot: "",
            status: RoundStatus::InReview,
        })
    }
}
