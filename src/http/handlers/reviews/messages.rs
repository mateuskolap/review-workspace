use laravel::prelude::*;

use super::steps::explanation::OfferedModel;
use crate::chat;
use crate::models::{Review, ReviewRound, RoundStatus, Step};

/// A question of the reviewer to the AI, in the chat of a step or of the whole review.
#[laravel::input]
#[validate(anyone)]
pub struct Question {
    #[validate(
        required.message("Escreva a sua pergunta."),
        max_length(10000).message("A pergunta pode ter no máximo :max caracteres.")
    )]
    pub content: String,
    #[validate(
        required.message("Escolha o modelo da IA."),
        OfferedModel.message("Escolha um modelo da lista.")
    )]
    pub model: String,
}

/// Asks the AI something about the whole review.
pub async fn store(review: Review, Valid(question): Valid<Question>) -> laravel::Result<Redirect> {
    let round = review
        .rounds()
        .order_by(ReviewRound::number.desc())
        .first_or_fail()
        .await?;

    if round.status != RoundStatus::InReview {
        laravel::abort!(409, "Esta rodada não está aberta para revisão.");
    }

    ask(&review, None, question).await
}

/// Asks one question at a time: the agent's session can't take another until it answers.
pub(super) async fn ask(review: &Review, step: Option<&Step>, question: Question) -> laravel::Result<Redirect> {
    if chat::is_answering(review, step).await? {
        laravel::abort!(409, "A IA ainda está respondendo à pergunta anterior.");
    }

    chat::ask(review, step, question.content.trim(), &question.model).await?;

    Ok(Redirect::back())
}
