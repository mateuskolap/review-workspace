use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::Review;

/// One execution of the local agent: what it was for, the command, and what it printed.
#[model]
pub struct AgentRun {
    pub id: u64,
    pub review_id: Option<u64>,
    pub purpose: RunPurpose,
    #[default]
    pub status: RunStatus,
    /// The command line without the prompt, which goes through standard input.
    pub command: String,
    /// The agent's session, once the agent reports it; resuming it continues the conversation.
    pub session_id: Option<String>,
    /// What the agent printed, one event per line, without the partial text the final messages repeat.
    #[default]
    #[serde(skip)]
    pub log: String,
    pub error: Option<String>,
    pub started_at: Option<Timestamp>,
    pub finished_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub review: BelongsTo<Option<Review>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RunPurpose {
    Explain,
    Conventions,
    Intent,
    Chat,
    EvaluateRequests,
    ApplyBatch,
    TitleParts,
    /// The test run of the diagnostics page.
    Diagnostic,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    /// Waiting for a free slot under the limit of simultaneous runs.
    #[default]
    Queued,
    Running,
    Succeeded,
    Failed,
}

#[factory(AgentRun)]
pub struct AgentRunFactory;

impl AgentRunFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<AgentRun> {
        create!(AgentRun {
            purpose: RunPurpose::Diagnostic,
            command: "claude -p",
        })
    }
}
