//! Reviews of a change that comes as a `.patch` file, with no commit to read the rest of the code from.

mod support;

use app::explanations;
use app::http::handlers::reviews;
use app::models::{
    ChangeRequest, Decision, Delivery, DeliveryStatus, EvaluationStatus, Intent, Message, Repository, Request,
    RequestStatus, Review, ReviewRound, ReviewStatus, RoundStatus, Source, SourceType, Step,
};
use laravel::model::{create, update};
use laravel::process::{self, Invocation};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;
use support::{GitRepository, real_git};

const CART: &str = "pub fn total() -> u8 {\n    2\n}\n\npub fn discount() -> u8 {\n    1\n}\n";
const FIXED_CART: &str = "pub fn total() -> u16 {\n    2\n}\n\npub fn discount() -> u8 {\n    1\n}\n";

/// A repository with instructions on its default branch, which the working tree left for another one.
async fn repository() -> laravel::Result<(GitRepository, Repository)> {
    let git = GitRepository::new().await;
    git.commit_files("Add the rules", &[("AGENTS.md", "Todo valor é `u16`.\n")])
        .await;
    git.git(&["switch", "--create", "elsewhere"]).await;
    git.commit_files("Change the rules", &[("AGENTS.md", "Outra regra.\n")])
        .await;

    let repository = create!(Repository {
        name: "project",
        path: git.path(),
        default_branch: "main",
    })
    .await?;

    Ok((git, repository))
}

/// The patch of one commit with the files, made somewhere else.
async fn patch(files: &[(&str, &str)]) -> String {
    let git = GitRepository::new().await;
    git.commit_files("feat: adiciona o carrinho", files).await;

    git.format_patch(1).await
}

async fn open(app: &Application, repository: &Repository, patch: &str) -> TestResponse {
    app.post("/reviews")
        .from("/reviews")
        .form([
            ("repository_id", repository.id.to_string().as_str()),
            ("source_type", "patch"),
            ("patch", patch),
            ("name", "Carrinho"),
            ("model", "haiku"),
        ])
        .await
}

async fn opened(app: &Application, repository: &Repository, patch: &str) -> laravel::Result<Review> {
    open(app, repository, patch).await;

    Review::query().first_or_fail().await
}

async fn round(review: &Review, number: u32) -> laravel::Result<ReviewRound> {
    review
        .rounds()
        .filter(ReviewRound::number.eq(number))
        .first_or_fail()
        .await
}

async fn steps(round: &ReviewRound) -> laravel::Result<Vec<Step>> {
    round.steps().order_by(Step::position).get().await
}

async fn step(round: &ReviewRound, symbol: &str) -> laravel::Result<Step> {
    round.steps().filter(Step::symbol_name.eq(symbol)).first_or_fail().await
}

fn names(steps: &[Step]) -> Vec<&str> {
    steps.iter().filter_map(|step| step.symbol_name.as_deref()).collect()
}

/// Asks for a change in `total` and approves the rest.
async fn decide_all(app: &Application, review: &Review, round: &ReviewRound) -> laravel::Result<()> {
    for step in steps(round).await? {
        let decision = if step.symbol_name.as_deref() == Some("total") {
            "change_requested"
        } else {
            "approved"
        };

        app.put(format!("/reviews/{}/steps/{}/decision", review.id, step.id))
            .form([("decision", decision), ("body", "Devolva u16.")])
            .await;
    }

    Ok(())
}

async fn send(app: &Application, review: &Review, by_hand: bool) -> TestResponse {
    let url = format!("/reviews/{}/batch", review.id);
    let mut form = vec![("body", "Corrija o total.")];

    if by_hand {
        form.push(("by_hand", "true"));
    }

    app.post(&url).from(&url).form(form).await
}

async fn open_round(app: &Application, review: &Review, patch: &str) -> TestResponse {
    app.post(format!("/reviews/{}/rounds", review.id))
        .from(&format!("/reviews/{}/batch", review.id))
        .form([("patch", patch)])
        .await
}

fn input(process: &Invocation) -> String {
    String::from_utf8_lossy(process.input().unwrap_or_default()).into_owned()
}

/// What Claude Code prints for an answer in the requested structure.
fn answer(output: Value) -> String {
    format!(
        "{}\n",
        json!({
            "type": "result", "subtype": "success", "is_error": false, "session_id": "s1",
            "result": output.to_string(), "structured_output": output,
        })
    )
}

#[laravel::test]
async fn a_patch_opens_a_review_with_a_step_for_each_symbol(app: Application) -> laravel::Result<()> {
    let (_git, repository) = repository().await?;
    let patch = patch(&[("src/cart.rs", CART)]).await;

    let response = open(&app, &repository, &patch).await;

    let review = Review::query().first_or_fail().await?;
    response.assert_redirect_to_route(reviews::show, &review);
    assert_eq!(review.source_type, SourceType::Patch);
    assert_eq!(
        review.source,
        Source::Patch {
            name: "Carrinho".to_owned()
        }
    );

    let round = round(&review, 1).await?;
    assert_eq!(round.status, RoundStatus::InReview);
    assert_eq!((round.base_ref.as_deref(), round.head_ref.as_deref()), (None, None));
    assert_eq!(round.patch.as_deref(), Some(patch.as_str()));
    assert_eq!(names(&steps(&round).await?), ["total", "discount"]);

    app.get(format!("/reviews/{}", review.id))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Reviews/Show")
        .has_count("steps", 2)
        .missing("round.patch");

    Ok(())
}

#[laravel::test]
async fn a_patch_needs_a_name_and_a_change_to_a_file(app: Application) -> laravel::Result<()> {
    let (_git, repository) = repository().await?;

    open(&app, &repository, "Segue o patch em anexo.")
        .await
        .assert_redirect_back_with_errors(&["patch"]);

    app.post("/reviews")
        .from("/reviews")
        .form([
            ("repository_id", repository.id.to_string().as_str()),
            ("source_type", "patch"),
        ])
        .await
        .assert_invalid_messages(&[
            ("patch", "Escolha um arquivo ou cole o patch."),
            ("name", "Dê um nome à revisão."),
        ]);

    assert_eq!(Review::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_patch_larger_than_the_usual_limit_is_accepted(app: Application) -> laravel::Result<()> {
    let (_git, repository) = repository().await?;
    let text = "uma linha comum de texto\n".repeat(120_000);
    let patch = patch(&[("notes.txt", &text)]).await;
    assert!(patch.len() > 2 * 1024 * 1024);

    let review = opened(&app, &repository, &patch).await?;

    assert_eq!(steps(&round(&review, 1).await?).await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn only_an_identical_patch_is_refused(app: Application) -> laravel::Result<()> {
    let (_git, repository) = repository().await?;
    let first = patch(&[("src/cart.rs", CART)]).await;
    open(&app, &repository, &first).await;

    // The same change in another e-mail is the same patch...
    let again = first.replace("Reviewer", "Someone");
    open(&app, &repository, &again)
        .await
        .assert_redirect_back_with_errors(&["patch"])
        .assert_invalid_messages(&[("patch", "Este patch já está na revisão “Carrinho” deste repositório.")]);
    assert_eq!(Review::query().count().await?, 1);

    open(&app, &repository, &patch(&[("src/cart.rs", FIXED_CART)]).await).await;
    assert_eq!(Review::query().count().await?, 2);

    Ok(())
}

#[laravel::test]
async fn the_form_reads_a_patch_before_opening_its_review(app: Application) -> laravel::Result<()> {
    let (_git, repository) = repository().await?;
    let id = repository.id.to_string();
    let text = patch(&[("src/cart.rs", CART)]).await;

    app.post("/review-form/patch")
        .form([("repository_id", id.as_str()), ("patch", text.as_str())])
        .await
        .assert_ok()
        .assert_json(json!({
            "subject": "feat: adiciona o carrinho",
            "files": ["src/cart.rs"],
            "sessions": [],
        }));

    assert_eq!(Review::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn the_conventions_of_a_patch_are_the_ones_of_the_default_branch(app: Application) -> laravel::Result<()> {
    let (_git, repository) = repository().await?;
    let review = opened(&app, &repository, &patch(&[("src/cart.rs", CART)]).await).await?;

    let response = app.get(format!("/reviews/{}/conventions", review.id)).await;

    response.assert_ok();
    assert!(response.text().contains("Todo valor é"));
    assert!(!response.text().contains("Outra regra"));

    Ok(())
}

#[laravel::test]
async fn an_explanation_gets_only_the_patch_and_is_told_so(app: Application) -> laravel::Result<()> {
    let (git, repository) = repository().await?;
    let review = opened(&app, &repository, &patch(&[("src/cart.rs", CART)]).await).await?;
    let total = step(&round(&review, 1).await?, "total").await?;
    let default_branch = git.rev_parse("main").await;

    let processes = process::fake().with(
        "*claude *",
        answer(json!({ "summary": "Soma.", "changes": {}, "impacts": [] })),
    );
    explanations::explain(total, "haiku").await?;

    processes.assert_ran_where(|process| {
        let prompt = input(process);

        prompt.contains("- Símbolo: `total` (function)")
            && prompt.contains("    5 | pub fn discount() -> u8 {\n")
            && prompt.contains("versão nova, como o patch mostra")
            && prompt.contains("não presuma o que está fora do patch")
            && prompt.contains("Todo valor é `u16`.")
            && prompt.contains("na branch padrão")
            && !prompt.contains(&format!("código revisado é o do commit {default_branch}"))
            && !prompt.contains("git diff")
    });

    Ok(())
}

#[laravel::test]
async fn the_chat_about_the_review_carries_the_code_of_the_patch(app: Application) -> laravel::Result<()> {
    let (_git, repository) = repository().await?;
    let review = opened(&app, &repository, &patch(&[("src/cart.rs", CART)]).await).await?;
    let output = json!({
        "type": "result", "subtype": "success", "is_error": false, "session_id": "s1", "result": "Porque sim.",
    });
    let processes = process::fake().with("*claude *", format!("{output}\n"));

    app.post(format!("/reviews/{}/messages", review.id))
        .form([("content", "Por que 2?"), ("model", "haiku")])
        .await;

    processes.assert_ran_where(|process| {
        let prompt = input(process);

        prompt.contains("- Mudança: um patch, \"Carrinho\"")
            && prompt.contains("+pub fn discount() -> u8 {")
            && prompt.contains("não presuma o que está fora do patch")
            && !prompt.contains("git diff")
            && !prompt.contains("git show")
    });
    assert_eq!(
        Message::query()
            .order_by(Message::id.desc())
            .first_or_fail()
            .await?
            .content,
        "Porque sim."
    );

    Ok(())
}

#[laravel::test]
async fn the_adherence_of_a_patch_does_not_name_a_commit(app: Application) -> laravel::Result<()> {
    let (_git, repository) = repository().await?;
    let mut review = opened(&app, &repository, &patch(&[("src/cart.rs", CART)]).await).await?;
    let intent = Intent {
        requests: vec![Request {
            text: "Crie o carrinho".to_owned(),
            sent_at: Timestamp::now(),
        }],
        plan: None,
        skills: Vec::new(),
        left_out: 0,
    };
    update!(review { intent: Some(intent) }).await?;
    let processes = process::fake().with(
        "*claude *",
        answer(json!({ "summary": "Bate.", "not_done": [], "not_asked": [] })),
    );

    app.post(format!("/reviews/{}/adherence", review.id))
        .form([("model", "haiku")])
        .await;

    processes.assert_ran_where(|process| {
        let prompt = input(process);

        prompt.contains("não presuma o que está fora do patch") && !prompt.contains("HEAD")
    });

    Ok(())
}

#[laravel::test]
async fn the_batch_of_a_patch_is_taken_by_hand(app: Application) -> laravel::Result<()> {
    let (_git, repository) = repository().await?;
    let mut review = opened(&app, &repository, &patch(&[("src/cart.rs", CART)]).await).await?;
    update!(review {
        agent_session_id: "5b1f0c7e-4d2a-4a8e-9f3b-0c1d2e3f4a5b"
    })
    .await?;
    let round = round(&review, 1).await?;
    decide_all(&app, &review, &round).await?;

    let page = app.get(format!("/reviews/{}/batch", review.id)).await;
    page.assert_ok()
        .assert_inertia()
        .component("Reviews/Batch")
        .equals("destination", Value::Null);
    let text = page.text();
    assert!(text.contains("parte de um novo patch"));
    assert!(!text.contains("Commite as correções"));

    // Even with the session, nobody knows which branch the agent should commit to...
    send(&app, &review, false).await.assert_invalid_messages(&[(
        "batch",
        "Um patch não diz em que branch o agente deve trabalhar. Copie o lote e leve-o ao agente.",
    )]);
    assert_eq!(Delivery::query().count().await?, 0);

    send(&app, &review, true).await.assert_redirect();
    assert_eq!(Delivery::query().first_or_fail().await?.status, DeliveryStatus::ByHand);
    assert_eq!(
        ReviewRound::find_or_fail(round.id).await?.status,
        RoundStatus::BatchSent
    );

    app.post(format!("/reviews/{}/commit-request", review.id))
        .from(&format!("/reviews/{}/batch", review.id))
        .await
        .assert_redirect_back_with_errors(&["batch"]);

    Ok(())
}

#[laravel::test]
async fn a_second_patch_opens_a_round_with_only_what_changed(app: Application) -> laravel::Result<()> {
    let (_git, repository) = repository().await?;
    let first = patch(&[("src/cart.rs", CART)]).await;
    let review = opened(&app, &repository, &first).await?;
    decide_all(&app, &review, &round(&review, 1).await?).await?;
    let second = patch(&[("src/cart.rs", FIXED_CART)]).await;

    open_round(&app, &review, &second).await.assert_status(409);
    send(&app, &review, true).await;

    let processes = process::fake().with("git *", real_git).with(
        "*claude *",
        answer(json!({
            "requests": [{ "request": 1, "addressed": true, "note": "Agora devolve u16.", "steps": [1] }],
        })),
    );
    open_round(&app, &review, &second)
        .await
        .assert_redirect_to_route(reviews::show, &review);

    let next = round(&review, 2).await?;
    let changed = steps(&next).await?;
    assert_eq!(next.status, RoundStatus::InReview);
    assert_eq!(names(&changed), ["total"]);
    assert!(
        changed[0]
            .diff
            .contains("-pub fn total() -> u8 {\n+pub fn total() -> u16 {")
    );

    // The request made in the first patch was checked against what the second one changed...
    assert_eq!(next.evaluation_status, Some(EvaluationStatus::Ready));
    let request = ChangeRequest::query().first_or_fail().await?;
    assert_eq!(request.status, RequestStatus::Addressed);
    processes.assert_ran_where(|process| {
        let prompt = input(process);

        prompt.contains("no patch da rodada 1") && prompt.contains("O que o novo patch da mudança tem de diferente")
    });

    // An explanation in the new round reads both patches...
    let _processes = process::fake().with(
        "*claude *",
        answer(json!({ "summary": "Alarga o total.", "changes": {}, "impacts": [] })),
    );
    explanations::explain(changed[0].clone(), "haiku").await?;
    assert!(Step::find_or_fail(changed[0].id).await?.explanation.is_some());

    Ok(())
}

#[laravel::test]
async fn a_patch_that_brings_nothing_new_opens_no_round(app: Application) -> laravel::Result<()> {
    let (_git, repository) = repository().await?;
    let first = patch(&[("src/cart.rs", CART)]).await;
    let review = opened(&app, &repository, &first).await?;
    decide_all(&app, &review, &round(&review, 1).await?).await?;
    send(&app, &review, true).await;

    open_round(&app, &review, &first).await.assert_invalid_messages(&[(
        "patch",
        "Este patch muda o mesmo que o da rodada 1: não há nada novo para revisar.",
    )]);
    open_round(&app, &review, "nada")
        .await
        .assert_redirect_back_with_errors(&["patch"]);
    app.post(format!("/reviews/{}/rounds", review.id))
        .from(&format!("/reviews/{}/batch", review.id))
        .await
        .assert_redirect_back_with_errors(&["patch"]);
    assert_eq!(review.rounds().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn a_completed_review_of_a_patch_goes_on_with_a_new_one(app: Application) -> laravel::Result<()> {
    let (_git, repository) = repository().await?;
    let review = opened(&app, &repository, &patch(&[("src/cart.rs", CART)]).await).await?;

    for mut step in steps(&round(&review, 1).await?).await? {
        update!(step {
            decision: Decision::Approved
        })
        .await?;
    }

    app.post(format!("/reviews/{}/closure", review.id)).await;
    assert_eq!(Review::find_or_fail(review.id).await?.status, ReviewStatus::Completed);

    open_round(&app, &review, &patch(&[("src/cart.rs", FIXED_CART)]).await).await;

    assert_eq!(Review::find_or_fail(review.id).await?.status, ReviewStatus::Open);
    assert_eq!(names(&steps(&round(&review, 2).await?).await?), ["total"]);

    Ok(())
}
