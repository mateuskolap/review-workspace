use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Message, Review, Step};

/// A chat between the reviewer and the AI: one for each step they ask about, and one for the whole review.
#[model]
pub struct Conversation {
    pub id: u64,
    pub review_id: u64,
    /// The step the conversation is about; none in the one about the whole review.
    pub step_id: Option<u64>,
    /// The agent's session, resumed at each question so the AI remembers the ones before.
    pub agent_session_id: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub review: BelongsTo<Review>,
    #[belongs_to]
    pub step: BelongsTo<Option<Step>>,
    #[has_many]
    pub messages: HasMany<Message>,
}

#[factory(Conversation)]
pub struct ConversationFactory;

impl ConversationFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Conversation> {
        create!(Conversation {
            review: Review::factory(),
        })
    }
}
