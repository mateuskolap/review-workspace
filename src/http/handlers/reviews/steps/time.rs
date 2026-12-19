use laravel::prelude::*;

use super::open_round_of;
use crate::actions;
use crate::models::{Review, Step};

#[laravel::input]
#[validate(anyone)]
pub struct TimeSpent {
    #[validate(min_value(1), max_value(3600))]
    pub seconds: u32,
}

pub async fn update(review: Review, step: Step, Valid(form): Valid<TimeSpent>) -> laravel::Result<StatusCode> {
    open_round_of(&review, &step).await?;
    actions::steps::add_time(step, form.seconds).await?;

    Ok(StatusCode::NO_CONTENT)
}
