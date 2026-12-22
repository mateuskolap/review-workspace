use laravel::prelude::*;

use super::open_round_of;
use crate::http::handlers::reviews::messages::{Question, ask};
use crate::models::{Review, Step};

/// Asks the AI something about the step.
pub async fn store(review: Review, step: Step, Valid(question): Valid<Question>) -> laravel::Result<Redirect> {
    open_round_of(&review, &step).await?;

    ask(&review, Some(&step), question).await
}
