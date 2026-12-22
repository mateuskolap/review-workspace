use laravel::db::Json;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{ReviewRound, ToolUse};

/// Something handed to the agent's own session at the end of a round, with what the agent did about it, which grows
/// while it works.
#[model]
pub struct Delivery {
    pub id: u64,
    pub round_id: u64,
    pub kind: DeliveryKind,
    /// The text the agent got, as the reviewer left it.
    pub body: String,
    /// The model that does the work; none to leave the choice to the agent.
    pub model: Option<String>,
    #[default]
    pub status: DeliveryStatus,
    /// What the agent wrote while it worked, in Markdown.
    #[default]
    pub content: String,
    #[default]
    pub events: Json<Vec<ToolUse>>,
    /// Why the agent did not finish, for the reviewer.
    pub error: Option<String>,
    /// The files that had uncommitted changes before the round's first delivery, which are not the agent's.
    #[default]
    pub uncommitted_before: Json<Vec<String>>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub round: BelongsTo<ReviewRound>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum DeliveryKind {
    /// The round's requests.
    Batch,
    /// Asks the agent to commit what it left uncommitted.
    Commit,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum DeliveryStatus {
    /// On its way, or with the agent working on it.
    #[default]
    Sending,
    Done,
    Failed,
    /// The reviewer took it to the agent themselves, so the panel doesn't know how it went.
    ByHand,
}

#[factory(Delivery)]
pub struct DeliveryFactory;

impl DeliveryFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Delivery> {
        create!(Delivery {
            round: ReviewRound::factory(),
            kind: DeliveryKind::Batch,
            body: "Fix this",
        })
    }
}
