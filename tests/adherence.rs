mod support;

use app::adherence;
use app::http::handlers::reviews;
use app::jobs::{AnalyzeAdherence, AnalyzeRound};
use app::models::{
    Adherence, AdherenceNote, AdherenceStatus, Intent, Repository, Request, Review, ReviewRound, RoundStatus, Source,
    SourceType, Step, StepKind,
};
use laravel::model::{create, update};
use laravel::process::{self, Invocation};
use laravel::queue;
use laravel::testing::prelude::*;
use serde_json::Value;
use support::GitRepository;

/// A review with what was asked, whose open round has a step with code and a generated one.
async fn open_review(git: &GitRepository) -> laravel::Result<(Review, ReviewRound, Vec<Step>)> {
    let repository = create!(Repository {
        name: "project",
        path: git.path(),
        default_branch: "main",
    })
    .await?;
    let source = Source::Branches {
        base: "main".to_owned(),
        head: "feature".to_owned(),
    };
    let intent = Intent {
        requests: vec![Request {
            text: "Crie um carrinho com total".to_owned(),
            sent_at: laravel::now().into(),
        }],
        plan: Some("1. Criar `Cart`".to_owned()),
        skills: Vec::new(),
        left_out: 0,
    };
    let review = create!(Review {
        repository,
        source_type: SourceType::Branches,
        source,
        intent: Some(intent),
    })
    .await?;
    let round = ReviewRound::factory()
        .for_(ReviewRound::review, &review)
        .create()
        .await?;
    let mut steps = Vec::new();

    for (position, kind, diff) in [
        (1u32, StepKind::Symbol, "@@ -0,0 +1 @@\n+pub struct Cart;\n"),
        (2, StepKind::Generated, "@@ -1 +1 @@\n-lock 1\n+lock 2\n"),
    ] {
        steps.push(
            Step::factory()
                .for_(Step::round, &round)
                .state(move |step, _| step.position(position).kind(kind).diff(diff))
                .create()
                .await?,
        );
    }

    Ok((review, round, steps))
}

fn answer(output: &Value) -> String {
    format!(
        "{}\n",
        json!({
            "type": "result", "subtype": "success", "is_error": false, "session_id": "s1",
            "result": output.to_string(), "structured_output": output,
        })
    )
}

fn argument(process: &Invocation, flag: &str) -> Option<String> {
    let mut arguments = process.arguments().iter().map(|argument| argument.to_string_lossy());
    arguments.find(|argument| argument == flag)?;

    arguments.next().map(Into::into)
}

#[laravel::test]
async fn the_adherence_is_analyzed_once_the_script_is_ready(app: Application) -> laravel::Result<()> {
    let git = GitRepository::new().await;
    let (mut review, mut round, _) = open_review(&git).await?;
    let base_ref = git.rev_parse("HEAD").await;
    git.commit_files("Add the cart", &[("src/cart.rs", "pub struct Cart;\n")])
        .await;
    let head_ref = git.rev_parse("HEAD").await;
    let queue = queue::fake();
    update!(round { base_ref, head_ref }).await?;

    let analysis = || AnalyzeRound {
        round: round.clone(),
        model: "haiku".to_owned(),
    };

    app.job(analysis()).await.assert_succeeded();

    queue.assert_pushed_where::<AnalyzeAdherence>(|job| job.round.id == round.id && job.model == "haiku");
    assert_eq!(
        ReviewRound::find_or_fail(round.id).await?.adherence_status,
        Some(AdherenceStatus::Generating)
    );

    // Without a session of the agent, nobody knows what was asked for...
    update!(review { intent: None::<Intent> }).await?;
    app.job(analysis()).await.assert_succeeded();

    queue.assert_pushed_times::<AnalyzeAdherence>(1);

    Ok(())
}

#[laravel::test]
async fn an_analysis_stops_quietly_when_its_review_is_deleted(_app: Application) -> laravel::Result<()> {
    let git = GitRepository::new().await;
    let (review, round, _) = open_review(&git).await?;
    review.delete().await?;

    adherence::analyze(round, "sonnet").await?;

    assert_eq!(ReviewRound::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn the_adherence_is_analyzed_when_the_reviewer_asks(app: Application) -> laravel::Result<()> {
    let git = GitRepository::new().await;
    let (review, round, _) = open_review(&git).await?;
    let queue = queue::fake();

    app.get(format!("/reviews/{}", review.id))
        .await
        .assert_inertia()
        .equals("round.adherence_status", Value::Null)
        .equals("adherence", Value::Null);

    app.post(format!("/reviews/{}/adherence", review.id))
        .from(&format!("/reviews/{}", review.id))
        .form([("model", "haiku")])
        .await
        .assert_redirect_to_route(reviews::show, &review);

    assert_eq!(
        ReviewRound::find_or_fail(round.id).await?.adherence_status,
        Some(AdherenceStatus::Generating)
    );
    queue.assert_pushed_where::<AnalyzeAdherence>(|job| job.round.id == round.id && job.model == "haiku");

    // One at a time...
    app.post(format!("/reviews/{}/adherence", review.id))
        .form([("model", "haiku")])
        .await
        .assert_status(409);

    Ok(())
}

#[laravel::test]
async fn some_reviews_have_no_adherence_to_analyze(app: Application) -> laravel::Result<()> {
    let git = GitRepository::new().await;
    let (review, mut round, _) = open_review(&git).await?;
    let without_session = ReviewRound::factory().create().await?;
    let queue = queue::fake();

    app.post(format!("/reviews/{}/adherence", review.id))
        .from(&format!("/reviews/{}", review.id))
        .form([("model", "gpt-4")])
        .await
        .assert_redirect_back_with_errors(&["model"]);

    app.post(format!("/reviews/{}/adherence", without_session.review_id))
        .form([("model", "sonnet")])
        .await
        .assert_status(409);

    update!(round {
        status: RoundStatus::Closed
    })
    .await?;

    app.post(format!("/reviews/{}/adherence", review.id))
        .form([("model", "sonnet")])
        .await
        .assert_status(409);

    queue.assert_nothing_pushed();

    Ok(())
}

#[laravel::test]
async fn the_ai_compares_the_steps_with_what_was_asked(app: Application) -> laravel::Result<()> {
    let git = GitRepository::new().await;
    let (review, round, steps) = open_review(&git).await?;
    let processes = process::fake().with(
        "*claude *",
        answer(&json!({
            "summary": "Falta o total.",
            "not_done": [{ "text": "O total não foi feito.", "steps": [] }],
            "not_asked": [{ "text": "`Cart` é público.", "steps": [1, 99] }],
        })),
    );

    app.job(AnalyzeAdherence {
        round: round.clone(),
        model: "sonnet".to_owned(),
    })
    .await
    .assert_succeeded();

    processes.assert_ran_where(|process| {
        let prompt = String::from_utf8_lossy(process.input().unwrap_or_default()).into_owned();

        prompt.contains("Crie um carrinho com total")
            && prompt.contains("1. Criar `Cart`")
            && prompt.contains("+pub struct Cart;")
            && prompt.contains("### Passo 2")
            && !prompt.contains("lock 2")
            && process.path() == git.root()
            && argument(process, "--model").as_deref() == Some("sonnet")
            && argument(process, "--tools").as_deref() == Some("Read,Grep,Glob")
    });

    let round = ReviewRound::find_or_fail(round.id).await?;

    assert_eq!(round.adherence_status, Some(AdherenceStatus::Ready));
    assert_eq!(
        round.adherence,
        Some(Adherence {
            model: "sonnet".to_owned(),
            summary: "Falta o total.".to_owned(),
            not_done: vec![AdherenceNote {
                text: "O total não foi feito.".to_owned(),
                steps: Vec::new(),
            }],
            not_asked: vec![AdherenceNote {
                text: "`Cart` é público.".to_owned(),
                steps: vec![steps[0].id],
            }],
            unseen_steps: 0,
        })
    );

    app.get(format!("/reviews/{}", review.id))
        .await
        .assert_inertia()
        .equals("adherence.summary", "Falta o total.")
        .equals("adherence.not_asked.0.steps", json!([steps[0].id]));

    Ok(())
}

#[laravel::test]
async fn code_that_does_not_fit_is_left_out_and_counted(app: Application) -> laravel::Result<()> {
    let git = GitRepository::new().await;
    let (_, round, mut steps) = open_review(&git).await?;
    let step = &mut steps[0];
    let diff = format!("@@ -0,0 +1 @@\n+{}\n", "x".repeat(200_000));
    update!(step { diff }).await?;

    let processes = process::fake().with(
        "*claude *",
        answer(&json!({ "summary": "Corresponde.", "not_done": [], "not_asked": [] })),
    );

    app.job(AnalyzeAdherence {
        round: round.clone(),
        model: "sonnet".to_owned(),
    })
    .await
    .assert_succeeded();

    processes.assert_ran_where(|process| {
        String::from_utf8_lossy(process.input().unwrap_or_default()).contains("(código omitido")
    });
    assert_eq!(
        ReviewRound::find_or_fail(round.id)
            .await?
            .adherence
            .map(|adherence| adherence.unseen_steps),
        Some(1)
    );

    Ok(())
}

#[laravel::test]
async fn a_failed_analysis_keeps_the_reason(app: Application) -> laravel::Result<()> {
    let git = GitRepository::new().await;
    let (_, round, _) = open_review(&git).await?;
    let failure = json!({
        "type": "result", "subtype": "error_during_execution", "is_error": true,
        "errors": ["Limite de uso atingido."],
    });
    let _processes = process::fake().with(
        "*claude *",
        process::result().output(format!("{failure}\n")).exit_code(1),
    );

    app.job(AnalyzeAdherence {
        round: round.clone(),
        model: "sonnet".to_owned(),
    })
    .await
    .assert_succeeded();

    let round = ReviewRound::find_or_fail(round.id).await?;

    assert_eq!(round.adherence_status, Some(AdherenceStatus::Failed));
    assert_eq!(round.adherence_error.as_deref(), Some("Limite de uso atingido."));

    Ok(())
}
