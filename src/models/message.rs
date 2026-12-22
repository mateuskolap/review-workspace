use laravel::db::Json;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::agents::ActivityKind;
use crate::models::Conversation;

/// One question of the reviewer, or one answer of the AI, which grows while the AI writes it.
#[model]
pub struct Message {
    pub id: u64,
    pub conversation_id: u64,
    pub role: MessageRole,
    #[default]
    pub content: String,
    /// What the AI did while it answered, such as the commands it ran, in order.
    #[default]
    pub events: Json<Vec<ToolUse>>,
    #[default]
    pub status: MessageStatus,
    /// Why the answer failed, for the reviewer.
    pub error: Option<String>,
    /// The model that answers, as the agent knows it.
    pub model: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub conversation: BelongsTo<Conversation>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum MessageRole {
    User,
    Assistant,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum MessageStatus {
    /// The AI is still answering.
    Generating,
    #[default]
    Ready,
    Failed,
}

/// Something the AI did while it answered.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolUse {
    pub id: String,
    pub kind: ActivityKind,
    /// The command it ran, the file it read, or what it searched for.
    pub detail: String,
    /// The end of what a command printed.
    pub output: Option<String>,
    pub status: ToolStatus,
    /// Where in the message's text it happened, in UTF-16 units, which is how the browser counts.
    pub position: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolStatus {
    Running,
    Done,
    /// A command that ended with an error, or a tool the review's permissions deny.
    Failed,
}

#[factory(Message)]
pub struct MessageFactory;

impl MessageFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Message> {
        create!(Message {
            conversation: Conversation::factory(),
            role: MessageRole::User,
            content: "Why did this change?",
        })
    }
}
