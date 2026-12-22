use laravel::db;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::Step;

/// What the reviewer asked the agent to do about a step; the requests of a round go together as its batch.
#[model]
pub struct ChangeRequest {
    pub id: u64,
    pub step_id: u64,
    pub kind: RequestKind,
    /// The reviewer's text: required to ask for a change, optional to ask for a revert.
    pub body: Option<String>,
    #[default]
    pub status: RequestStatus,
    /// The last round that looked at whether the request was met; none until one opens after it was sent.
    pub evaluated_in_round_id: Option<u64>,
    /// What the AI says about it in that round, once ready.
    pub evaluation: Option<Evaluation>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub step: BelongsTo<Step>,
}

/// The AI's opinion on whether a request was met. The request's status starts from it, but the reviewer has the last word.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, db::Json)]
pub struct Evaluation {
    /// The model that wrote it.
    pub model: String,
    pub addressed: bool,
    pub note: String,
    /// The ids of the steps of the round that answer the request.
    pub steps: Vec<u64>,
}

impl Evaluation {
    pub fn status(&self) -> RequestStatus {
        if self.addressed {
            RequestStatus::Addressed
        } else {
            RequestStatus::NotAddressed
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RequestKind {
    Change,
    Revert,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RequestStatus {
    /// Waiting for the round to close and the batch to be sent.
    #[default]
    Pending,
    /// The agent got it, in the round's batch.
    Sent,
    /// The next round has what it asked for.
    Addressed,
    /// The next round doesn't have it, so it goes again in that round's batch.
    NotAddressed,
    /// The reviewer no longer wants it.
    Dismissed,
}

impl RequestStatus {
    /// Whether the agent still owes it.
    pub fn is_outstanding(self) -> bool {
        !matches!(self, Self::Addressed | Self::Dismissed)
    }
}

#[factory(ChangeRequest)]
pub struct ChangeRequestFactory;

impl ChangeRequestFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<ChangeRequest> {
        create!(ChangeRequest {
            step: Step::factory(),
            kind: RequestKind::Change,
            body: "Explain this change",
        })
    }
}
