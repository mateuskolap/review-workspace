use laravel::prelude::*;

use super::split::open_round_of;
use crate::models::{Review, Split, TitlesStatus};
use crate::parts;

/// Asks the AI again for the titles of the parts, after it failed.
pub async fn store(review: Review) -> laravel::Result<Redirect> {
    let round = open_round_of(&review).await?;

    if round.split != Some(Split::Accepted) {
        laravel::abort!(409, "Esta rodada não está dividida em partes.");
    }

    if round.titles_status == Some(TitlesStatus::Generating) {
        laravel::abort!(409, "Os títulos das partes já estão sendo gerados.");
    }

    parts::request_titles(round, &review).await?;

    Ok(Redirect::back())
}
