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
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub step: BelongsTo<Step>,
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
