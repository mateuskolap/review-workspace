use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::models::{Step, SymbolKind};

/// A symbol on the other end of a use of a step's symbol, changed or not: someone who calls it, or someone it calls.
#[model]
pub struct StepLink {
    pub id: u64,
    pub step_id: u64,
    pub direction: LinkDirection,
    pub file_path: String,
    pub symbol_name: String,
    pub symbol_kind: SymbolKind,
    /// The 1-based line the symbol starts on, after the change, or before it for a symbol that was removed.
    pub line: u32,
    /// The step of the linked symbol, when it changed in the same round.
    pub linked_step_id: Option<u64>,

    #[belongs_to]
    pub step: BelongsTo<Step>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum LinkDirection {
    /// The linked symbol uses the step's symbol.
    Caller,
    /// The step's symbol uses the linked symbol.
    Callee,
}

#[factory(StepLink)]
pub struct StepLinkFactory;

impl StepLinkFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<StepLink> {
        create!(StepLink {
            step: Step::factory(),
            direction: LinkDirection::Caller,
            file_path: "src/main.rs",
            symbol_name: "main",
            symbol_kind: SymbolKind::Function,
            line: 1u32,
            linked_step_id: None,
        })
    }
}
