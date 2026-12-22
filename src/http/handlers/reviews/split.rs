use laravel::prelude::*;

use crate::models::{Review, ReviewRound, RoundStatus};
use crate::{actions, parts};

#[laravel::input]
#[validate(anyone)]
pub struct SplitChoice {
    /// Whether the script goes in parts, or as a single one.
    pub divided: bool,
}

/// Divides the latest round into parts, or keeps it whole. The reviewer can go back and forth while they review it.
pub async fn update(review: Review, Valid(form): Valid<SplitChoice>) -> laravel::Result<Redirect> {
    let round = open_round_of(&review).await?;

    if form.divided {
        parts::divide(&review, round).await?;
    } else {
        parts::keep_whole(round).await?;
    }

    Ok(Redirect::back())
}

/// The latest round, whose steps only change places while it is open for review.
pub(super) async fn open_round_of(review: &Review) -> laravel::Result<ReviewRound> {
    let round = actions::rounds::numbered(review, None).await?;

    if round.status != RoundStatus::InReview {
        laravel::abort!(409, "Esta rodada não está aberta para revisão.");
    }

    Ok(round)
}
