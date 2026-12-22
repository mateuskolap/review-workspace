use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{ReviewRound, Step};

/// A stretch of a large round's script, which depends on nothing but itself and the parts before it.
#[model]
pub struct RoundPart {
    pub id: u64,
    pub round_id: u64,
    /// The part's place in the round, counted from 1.
    pub position: u32,
    /// What the AI calls it; none until it does.
    pub title: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub round: BelongsTo<ReviewRound>,
    #[has_many(foreign_key = "part_id")]
    pub steps: HasMany<Step>,
}

#[factory(RoundPart)]
pub struct RoundPartFactory;

impl RoundPartFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<RoundPart> {
        create!(RoundPart {
            round: ReviewRound::factory(),
            position: 1u32,
        })
    }
}
