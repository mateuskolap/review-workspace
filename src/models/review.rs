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
    /// The agent that made the change and its session, when the reviewer linked one...
    pub agent: Option<ReviewedAgent>,
    pub agent_session_id: Option<String>,
    /// Why the session was taken for the one that made the change.
    pub session_match_reason: Option<String>,
    /// What was asked in the session; only the page that shows it reads it, as it can be long...
    #[serde(skip)]
    pub intent: Option<Intent>,
    /// The model picked when the review was opened, for what the AI does on its own.
    pub model: Option<String>,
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
    /// The change a `.patch` file brings, by the name the reviewer gave it. Each round keeps its own patch.
    Patch { name: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ReviewedAgent {
    ClaudeCode,
}

/// What the person asked the agent for, imported from its session when the review opens.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, db::Json)]
pub struct Intent {
    pub requests: Vec<Request>,
    /// The last plan the agent presented for the change.
    pub plan: Option<String>,
    /// The skills the agent loaded in the session.
    pub skills: Vec<String>,
    /// How many requests of the session were about other branches.
    pub left_out: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Request {
    pub text: String,
    pub sent_at: Timestamp,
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
