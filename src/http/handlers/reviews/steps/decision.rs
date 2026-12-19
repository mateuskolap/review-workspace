use laravel::prelude::*;

use super::open_round_of;
use crate::actions;
use crate::models::{Decision, Review, Step};

#[laravel::input]
#[validate(anyone)]
pub struct StepDecision {
    pub decision: Decision,
    #[validate(
        required_if(decision, "change_requested").message("Descreva a alteração que você quer."),
        max_length(10000).message("O texto pode ter no máximo :max caracteres.")
    )]
    pub body: Option<String>,
}

pub async fn update(review: Review, step: Step, Valid(form): Valid<StepDecision>) -> laravel::Result<Redirect> {
    open_round_of(&review, &step).await?;
    actions::steps::decide(step.clone(), form.decision, form.body).await?;

    Ok(redirect!(super::show, &review, &step))
}
