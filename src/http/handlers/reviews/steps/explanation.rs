use laravel::prelude::*;
use laravel::validation::{Field, RuleError, ValidationRule};

use super::open_round_of;
use crate::explanations;
use crate::models::{ExplanationStatus, Review, Step};

#[laravel::input]
#[validate(anyone)]
pub struct ExplanationRequest {
    #[validate(
        required.message("Escolha o modelo da IA."),
        OfferedModel.message("Escolha um modelo da lista.")
    )]
    pub model: String,
}

/// A model the agent offers for the AI's tasks. Like the framework's rules, it leaves an empty field to `required`.
pub struct OfferedModel;

impl ValidationRule for OfferedModel {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value.and_then(|value| value.as_str()) {
            None => Ok(()),
            Some(model) if explanations::offers(model) => Ok(()),
            _ => Err(field.reject("Escolha um modelo da lista.")),
        }
    }
}

/// Asks the AI to explain the step, with the model the reviewer picked.
pub async fn store(review: Review, step: Step, Valid(form): Valid<ExplanationRequest>) -> laravel::Result<Redirect> {
    open_round_of(&review, &step).await?;

    if !step.kind.is_explained() {
        laravel::abort!(409, "Passos movidos e gerados não passam pela IA.");
    }

    if step.explanation_status == Some(ExplanationStatus::Generating) {
        laravel::abort!(409, "A explicação deste passo já está sendo gerada.");
    }

    let step = explanations::request(step, &form.model).await?;

    Ok(redirect!(super::show, &review, &step))
}
