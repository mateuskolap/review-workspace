use app::http::handlers::{repositories, reviews::steps};
use app::models::{
    ChangeRequest, ChangeType, Conversation, Decision, Message, MessageRole, Repository, RequestKind, RequestStatus,
    Review, ReviewRound, ReviewStatus, RoundStatus, Source, SourceType, Step, StepKind, SymbolKind,
};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

async fn review_of(repository: &Repository, head: &str, status: ReviewStatus) -> laravel::Result<Review> {
    let source = Source::Branches {
        base: "main".to_owned(),
        head: head.to_owned(),
    };

    create!(Review {
        repository,
        source_type: SourceType::Branches,
        source,
        status,
    })
    .await
}

async fn round_of(review: &Review, number: u32, status: RoundStatus) -> laravel::Result<ReviewRound> {
    create!(ReviewRound {
        review,
        number,
        base_ref: "base",
        head_ref: "head",
        diff_snapshot: "",
        status,
    })
    .await
}

async fn step_of(round: &ReviewRound, position: u32, name: &str, decision: Decision) -> laravel::Result<Step> {
    create!(Step {
        round,
        position,
        kind: StepKind::Symbol,
        language: "rust",
        file_path: "src/cart.rs",
        symbol_name: name,
        symbol_kind: SymbolKind::Function,
        change_type: ChangeType::Modified,
        diff: "",
        lines_changed: 1u32,
        decision,
    })
    .await
}

async fn chat_of(review: &Review, step: Option<&Step>, messages: &[(MessageRole, &str)]) -> laravel::Result<()> {
    let conversation = create!(Conversation {
        review,
        step_id: step.map(|step| step.id),
    })
    .await?;

    for &(role, content) in messages {
        create!(Message {
            conversation: &conversation,
            role,
            content,
        })
        .await?;
    }

    Ok(())
}

/// A completed review of two rounds, with a request made in the first one and a chat about a step and the whole review.
async fn completed_review(repository: &Repository) -> laravel::Result<(Review, Step)> {
    let review = review_of(repository, "feat/cart", ReviewStatus::Completed).await?;
    let first = round_of(&review, 1, RoundStatus::BatchSent).await?;
    let second = round_of(&review, 2, RoundStatus::Closed).await?;

    step_of(&first, 1, "discount", Decision::Approved).await?;
    let total = step_of(&first, 2, "total", Decision::ChangeRequested).await?;
    step_of(&second, 1, "total", Decision::Approved).await?;

    create!(ChangeRequest {
        step: &total,
        kind: RequestKind::Change,
        body: "Valide a situação do carrinho\nantes de somar",
        status: RequestStatus::Addressed,
    })
    .await?;

    chat_of(
        &review,
        Some(&total),
        &[
            (MessageRole::User, "Por que somar aqui?"),
            (MessageRole::Assistant, "Porque o **desconto** depende do `subtotal`."),
            (MessageRole::User, "E o frete?"),
        ],
    )
    .await?;
    chat_of(
        &review,
        None,
        &[
            (MessageRole::User, "Falta algum teste?"),
            (MessageRole::Assistant, "Não falta nada."),
        ],
    )
    .await?;

    Ok((review, total))
}

fn search_url(repository: &Repository, query: &str) -> String {
    format!("/repositories/{}?q={query}", repository.id)
}

#[laravel::test]
async fn the_history_has_the_rounds_decisions_requests_and_chats_of_a_completed_review(
    app: Application,
) -> laravel::Result<()> {
    let repository = Repository::factory().create().await?;
    let (review, total) = completed_review(&repository).await?;

    app.get(&route!(repositories::show, &repository)?)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Repositories/Show")
        .equals("query", Value::Null)
        .has_count("entries", 1)
        .equals("entries.0.review.id", review.id)
        .equals("entries.0.review.status", "completed")
        .has_count("entries.0.rounds", 2)
        .equals("entries.0.rounds.0.number", 1)
        .equals("entries.0.rounds.0.decisions.approved", 1)
        .equals("entries.0.rounds.0.decisions.change_requested", 1)
        .has_count("entries.0.rounds.0.requests", 1)
        .equals("entries.0.rounds.0.requests.0.status", "addressed")
        .equals("entries.0.rounds.0.requests.0.step.id", total.id)
        .has_count("entries.0.rounds.0.chats", 1)
        .equals("entries.0.rounds.0.chats.0.first_question", "Por que somar aqui?")
        .equals("entries.0.rounds.0.chats.0.questions", 2)
        .equals("entries.0.rounds.1.decisions.approved", 1)
        .has_count("entries.0.rounds.1.requests", 0)
        .equals("entries.0.chat.first_question", "Falta algum teste?")
        .has_count("entries.0.matches", 0);

    Ok(())
}

#[laravel::test]
async fn the_history_has_only_the_reviews_of_the_repository_newest_first(app: Application) -> laravel::Result<()> {
    let repository = Repository::factory().create().await?;
    let older = review_of(&repository, "feat/older", ReviewStatus::Completed).await?;
    let newer = review_of(&repository, "feat/newer", ReviewStatus::Open).await?;
    Review::factory().create().await?;

    app.get(&route!(repositories::show, &repository)?)
        .await
        .assert_inertia()
        .has_count("entries", 2)
        .equals("entries.0.review.id", newer.id)
        .equals("entries.1.review.id", older.id);

    Ok(())
}

#[laravel::test]
async fn the_search_finds_requests_ignoring_case_accents_and_line_breaks(app: Application) -> laravel::Result<()> {
    let repository = Repository::factory().create().await?;
    let (review, total) = completed_review(&repository).await?;
    review_of(&repository, "feat/other", ReviewStatus::Open).await?;

    app.get(search_url(&repository, "SITUACAO%20do%20carrinho%20antes"))
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("entries", 1)
        .equals("entries.0.review.id", review.id)
        .has_count("entries.0.matches", 1)
        .equals("entries.0.matches.0.kind", "request")
        .equals("entries.0.matches.0.step.id", total.id)
        .equals("entries.0.matches.0.excerpt.before", "Valide a ")
        .equals("entries.0.matches.0.excerpt.found", "situação do carrinho\nantes")
        .equals("entries.0.matches.0.excerpt.after", " de somar");

    Ok(())
}

#[laravel::test]
async fn the_search_finds_questions_and_answers(app: Application) -> laravel::Result<()> {
    let repository = Repository::factory().create().await?;
    let (_, total) = completed_review(&repository).await?;

    app.get(search_url(&repository, "frete"))
        .await
        .assert_inertia()
        .has_count("entries.0.matches", 1)
        .equals("entries.0.matches.0.kind", "question")
        .equals("entries.0.matches.0.step.id", total.id);

    app.get(search_url(&repository, "desconto%20depende%20do%20subtotal"))
        .await
        .assert_inertia()
        .has_count("entries.0.matches", 1)
        .equals("entries.0.matches.0.kind", "answer");

    app.get(search_url(&repository, "falta"))
        .await
        .assert_inertia()
        .has_count("entries.0.matches", 2)
        .equals("entries.0.matches.0.kind", "question")
        .equals("entries.0.matches.1.kind", "answer")
        .equals("entries.0.matches.1.step", Value::Null);

    Ok(())
}

#[laravel::test]
async fn the_search_finds_a_review_by_its_branch_and_a_request_by_its_step(app: Application) -> laravel::Result<()> {
    let repository = Repository::factory().create().await?;
    completed_review(&repository).await?;

    app.get(search_url(&repository, "feat/cart"))
        .await
        .assert_inertia()
        .has_count("entries", 1)
        .has_count("entries.0.matches", 0);

    app.get(search_url(&repository, "src/cart.rs"))
        .await
        .assert_inertia()
        .has_count("entries.0.matches", 1)
        .equals("entries.0.matches.0.kind", "request")
        .equals("entries.0.matches.0.excerpt", Value::Null);

    Ok(())
}

#[laravel::test]
async fn a_search_without_results_is_empty_and_a_blank_one_shows_everything(app: Application) -> laravel::Result<()> {
    let repository = Repository::factory().create().await?;
    completed_review(&repository).await?;

    app.get(search_url(&repository, "inexistente"))
        .await
        .assert_inertia()
        .equals("query", "inexistente")
        .has_count("entries", 0);

    app.get(search_url(&repository, "%20%20"))
        .await
        .assert_inertia()
        .equals("query", Value::Null)
        .has_count("entries", 1);

    Ok(())
}

#[laravel::test]
async fn the_chat_about_the_review_opens_on_the_last_step_opened_or_the_first_one(
    app: Application,
) -> laravel::Result<()> {
    let repository = Repository::factory().create().await?;
    let review = review_of(&repository, "feat/cart", ReviewStatus::Open).await?;
    let round = round_of(&review, 1, RoundStatus::InReview).await?;
    let first = step_of(&round, 1, "discount", Decision::Pending).await?;
    let second = step_of(&round, 2, "total", Decision::Pending).await?;
    let history = route!(repositories::show, &repository)?;

    app.get(&history)
        .await
        .assert_inertia()
        .equals("entries.0.chat_step_id", first.id);

    app.get(&route!(steps::show, (&review, &second))?).await.assert_ok();

    app.get(&history)
        .await
        .assert_inertia()
        .equals("entries.0.chat_step_id", second.id);

    Ok(())
}
