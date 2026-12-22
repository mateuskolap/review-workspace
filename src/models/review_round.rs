use laravel::db::{self, Json};
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Delivery, Review, RoundPart, Step};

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
    /// The whole patch, in a review of patches: from the second round on, the diff is only what changed since the one
    /// before...
    #[serde(skip)]
    pub patch: Option<String>,
    #[default]
    pub uncommitted_files: Json<Vec<String>>,
    pub status: RoundStatus,
    /// How the change compares to what was asked, once ready...
    #[serde(skip)]
    pub adherence: Option<Adherence>,
    /// Where the analysis the reviewer asked for is; none until they ask.
    pub adherence_status: Option<AdherenceStatus>,
    /// Why the last analysis failed, for the reviewer.
    pub adherence_error: Option<String>,
    /// Where the check of the earlier requests is; none in a round with no earlier requests.
    pub evaluation_status: Option<EvaluationStatus>,
    /// Why the last check failed, for the reviewer.
    pub evaluation_error: Option<String>,
    /// How long the whole round should take to review, from its steps' own estimates.
    pub estimated_minutes: Option<u32>,
    /// What the reviewer made of dividing the round into parts; none until they say.
    pub split: Option<Split>,
    /// Where the titles of the parts are; none while the round is a single script.
    pub titles_status: Option<TitlesStatus>,
    /// Why the parts have no titles, for the reviewer.
    pub titles_error: Option<String>,
    /// When dividing the round, or going back, last gave its steps other numbers.
    pub numbered_at: Option<Timestamp>,
    /// The step the reviewer last opened while the round was in review, where they go on from; none until they open one.
    pub last_step_id: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub review: BelongsTo<Review>,
    #[has_many(foreign_key = "round_id")]
    pub steps: HasMany<Step>,
    #[has_many(foreign_key = "round_id")]
    pub parts: HasMany<RoundPart>,
    #[has_many(foreign_key = "round_id")]
    pub deliveries: HasMany<Delivery>,
}

impl ReviewRound {
    /// The commits the change goes from and to; none when it came as a patch.
    pub fn commits(&self) -> Option<(&str, &str)> {
        self.base_ref.as_deref().zip(self.head_ref.as_deref())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RoundStatus {
    Analyzing,
    InReview,
    /// The requests went to the agent, whether it is still working on them or not.
    BatchSent,
    /// The reviewer closed it with nothing to ask for.
    Closed,
    /// The analysis could not read the change, so the round has no script.
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AdherenceStatus {
    Generating,
    Ready,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum EvaluationStatus {
    Generating,
    Ready,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Split {
    /// The script goes in parts.
    Accepted,
    /// The script stays whole, whether the reviewer refused the parts or gave up on them.
    Declined,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TitlesStatus {
    Generating,
    Ready,
    Failed,
}

/// The AI's comparison between what was asked and what was done.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, db::Json)]
pub struct Adherence {
    /// The model that wrote it.
    pub model: String,
    pub summary: String,
    /// What was asked for and is missing, or only partly there.
    pub not_done: Vec<AdherenceNote>,
    /// What was done without being asked for.
    pub not_asked: Vec<AdherenceNote>,
    /// How many steps were too large for the AI to be shown their code.
    pub unseen_steps: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AdherenceNote {
    pub text: String,
    /// The ids of the steps it is about.
    pub steps: Vec<u64>,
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
