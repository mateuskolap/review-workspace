use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};

use crate::models::Step;

/// A rule of the reviewed repository that a step breaks, according to the AI.
#[model]
pub struct ConventionFinding {
    pub id: u64,
    pub step_id: u64,
    /// The document the rule is written in: a skill, a command, or the project's instructions.
    pub skill_path: String,
    pub rule: String,
    /// Where and how the step breaks it.
    pub message: String,
    /// Whether the agent that made the change had loaded the skill; none when the session doesn't tell.
    pub skill_loaded_by_agent: Option<bool>,

    #[belongs_to]
    pub step: BelongsTo<Step>,
}

#[factory(ConventionFinding)]
pub struct ConventionFindingFactory;

impl ConventionFindingFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<ConventionFinding> {
        create!(ConventionFinding {
            step: Step::factory(),
            skill_path: ".agents/skills/rust-style/SKILL.md",
            rule: "Never call `unwrap` outside tests.",
            message: "Line 2 calls `unwrap`.",
            skill_loaded_by_agent: None,
        })
    }
}
