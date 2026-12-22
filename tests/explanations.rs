mod support;

use app::explanations;
use app::http::handlers::reviews::steps;
use app::jobs::{AnalyzeRound, ExplainScript, ExplainStep};
use app::models::{
    AgentRun, ChangeNote, ChangeType, Explanation, ExplanationStatus, Intent, LineChange, Repository, Request, Review,
    ReviewRound, RoundStatus, Step, StepKind, SymbolKind,
};
use laravel::model::{create, update};
use laravel::process::{self, Invocation};
use laravel::queue;
use laravel::testing::prelude::*;
use serde_json::Value;
use support::GitRepository;

const SESSION: &str = "5b1f0c7e-4d2a-4a8e-9f3b-0c1d2e3f4a5b";

/// Forty lines of comments above the code, so the prompt's surroundings leave the first ones out.
fn filler() -> String {
    (1..=40).map(|line| format!("// line {line}\n")).collect()
}

/// A repository whose `feature` branch makes `one` use `helper`, changes `helper`, and bumps a lockfile.
async fn repository_with_feature() -> (GitRepository, Repository) {
    let git = GitRepository::new().await;
    let before = format!(
        "{}pub fn helper(a: u8) -> u8 {{\n    a\n}}\n\npub fn one() -> u8 {{\n    1\n}}\n",
        filler()
    );
    let after = format!(
        "{}pub fn helper(a: u8) -> u8 {{\n    a + 1\n}}\n\npub fn one() -> u8 {{\n    helper(1)\n}}\n",
        filler()
    );

    git.commit_files(
        "Add the library",
        &[("src/lib.rs", &before), ("Cargo.lock", "version = 1\n")],
    )
    .await;
    git.git(&["switch", "--create", "feature"]).await;
    git.commit_files(
        "Use the helper",
        &[("src/lib.rs", &after), ("Cargo.lock", "version = 2\n")],
    )
    .await;

    let repository = create!(Repository {
        name: "project",
        path: git.path(),
        default_branch: "main",
    })
    .await
    .expect("the repository");

    (git, repository)
}

/// Opens a review of `feature` against `main` and runs its analysis.
async fn analyzed_review(app: &Application, repository: &Repository) -> laravel::Result<(Review, ReviewRound)> {
    let _queue = queue::fake();

    app.post("/reviews")
        .from("/reviews")
        .form([
            ("repository_id", repository.id.to_string().as_str()),
            ("base", "main"),
            ("head", "feature"),
        ])
        .await;

    let review = Review::query().first_or_fail().await?;
    let round = review.rounds().first_or_fail().await?;
    app.job(AnalyzeRound {
        round: round.clone(),
        model: "sonnet".to_owned(),
    })
    .await
    .assert_succeeded();

    Ok((review, ReviewRound::find_or_fail(round.id).await?))
}

async fn step_named(round: &ReviewRound, name: &str) -> laravel::Result<Step> {
    round.steps().filter(Step::symbol_name.eq(name)).first_or_fail().await
}

/// A review whose round is open, with one step of Rust code, made without the analysis.
async fn open_review(kind: StepKind) -> laravel::Result<(Review, ReviewRound, Step)> {
    let review = Review::factory().create().await?;
    let round = create!(ReviewRound {
        review: &review,
        number: 1u32,
        base_ref: "base",
        head_ref: "head",
        diff_snapshot: "",
        status: RoundStatus::InReview,
    })
    .await?;
    let step = create!(Step {
        round: &round,
        position: 1u32,
        kind,
        language: "rust",
        file_path: "src/lib.rs",
        symbol_name: "run",
        symbol_kind: SymbolKind::Function,
        change_type: ChangeType::Modified,
        diff: "@@ -1 +1 @@\n-use a;\n+use b;\n",
        lines_changed: 2u32,
    })
    .await?;

    Ok((review, round, step))
}

fn explanation_url(review: &Review, step: &Step) -> String {
    format!("/reviews/{}/steps/{}/explanation", review.id, step.id)
}

/// What Claude Code prints for an answer in the requested structure.
fn answer(output: Value) -> String {
    [
        json!({ "type": "system", "subtype": "init", "session_id": SESSION }),
        json!({
            "type": "result", "subtype": "success", "is_error": false, "session_id": SESSION,
            "result": output.to_string(), "structured_output": output,
        }),
    ]
    .iter()
    .map(|line| format!("{line}\n"))
    .collect()
}

fn input(process: &Invocation) -> String {
    String::from_utf8_lossy(process.input().unwrap_or_default()).into_owned()
}

fn option(process: &Invocation, flag: &str) -> Option<String> {
    let arguments: Vec<String> = process
        .arguments()
        .iter()
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    let position = arguments.iter().position(|argument| argument == flag)?;

    arguments.get(position + 1).cloned()
}

/// A round open for review with `count` steps waiting for their explanations, in a repository that can't be read.
async fn waiting_round(count: u32) -> laravel::Result<ReviewRound> {
    let round = ReviewRound::factory().create().await?;

    for position in 1..=count {
        Step::factory()
            .for_(Step::round, &round)
            .state(move |step, _| step.position(position).explanation_status(ExplanationStatus::Queued))
            .create()
            .await?;
    }

    Ok(round)
}

async fn statuses(round: &ReviewRound) -> laravel::Result<Vec<Option<ExplanationStatus>>> {
    let steps = round.steps().order_by(Step::position).get().await?;

    Ok(steps.into_iter().map(|step| step.explanation_status).collect())
}

#[laravel::test]
async fn the_script_is_explained_in_order_once_it_is_ready(app: Application) -> laravel::Result<()> {
    let (_git, repository) = repository_with_feature().await;
    let (_review, round) = analyzed_review(&app, &repository).await?;
    let processes = process::fake().with(
        "*claude *",
        answer(json!({ "summary": "Muda o cálculo.", "changes": {}, "impacts": [] })),
    );

    app.job(AnalyzeRound {
        round: round.clone(),
        model: "haiku".to_owned(),
    })
    .await
    .assert_succeeded();

    // The lockfile, which comes first, never goes to the AI...
    assert_eq!(
        statuses(&round).await?,
        [None, Some(ExplanationStatus::Ready), Some(ExplanationStatus::Ready)]
    );
    assert_eq!(AgentRun::query().count().await?, 2);
    processes.assert_ran_where(|process| {
        option(process, "--model").as_deref() == Some("haiku")
            && input(process).contains("- Símbolo: `one` (function)")
            && input(process).contains("- Passo 2, `helper` (src/lib.rs): Muda o cálculo.")
    });

    Ok(())
}

#[laravel::test]
async fn the_script_gives_up_after_three_failures_in_a_row(_app: Application) -> laravel::Result<()> {
    let round = waiting_round(5).await?;

    explanations::explain_script(round.id, "sonnet", 0).await?;

    let failed = Some(ExplanationStatus::Failed);
    assert_eq!(statuses(&round).await?, [failed, failed, failed, None, None]);

    Ok(())
}

#[laravel::test]
async fn a_round_that_closes_stops_its_explanations(_app: Application) -> laravel::Result<()> {
    let mut round = waiting_round(2).await?;
    let queue = queue::fake();
    update!(round {
        status: RoundStatus::Closed
    })
    .await?;

    explanations::explain_script(round.id, "sonnet", 0).await?;

    assert_eq!(statuses(&round).await?, [None, None]);
    queue.assert_nothing_pushed();

    Ok(())
}

#[laravel::test]
async fn a_step_can_be_explained_ahead_of_its_turn(app: Application) -> laravel::Result<()> {
    let round = waiting_round(2).await?;
    let review = Review::find_or_fail(round.review_id).await?;
    let steps = round.steps().order_by(Step::position).get().await?;
    let queue = queue::fake();

    app.post(explanation_url(&review, &steps[0]))
        .form([("model", "opus")])
        .await
        .assert_redirect_to_route(steps::show, (&review, &steps[0]));
    explanations::explain_script(round.id, "sonnet", 0).await?;

    queue.assert_pushed_where::<ExplainStep>(|job| job.step.id == steps[0].id && job.model == "opus");
    queue.assert_pushed_where::<ExplainScript>(|job| job.step.id == steps[1].id && job.model == "sonnet");

    Ok(())
}

#[laravel::test]
async fn an_explanation_stops_quietly_when_its_review_is_deleted(_app: Application) -> laravel::Result<()> {
    let round = waiting_round(2).await?;
    let step = round.steps().order_by(Step::position).first_or_fail().await?;
    Review::find_or_fail(round.review_id).await?.delete().await?;

    explanations::explain_in_turn(step, "sonnet", 0).await?;

    assert_eq!(Step::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn asking_for_an_explanation_starts_it_with_the_picked_model(app: Application) -> laravel::Result<()> {
    let (review, _round, step) = open_review(StepKind::Symbol).await?;
    let queue = queue::fake();

    app.post(explanation_url(&review, &step))
        .form([("model", "opus")])
        .await
        .assert_redirect_to_route(steps::show, (&review, &step));

    assert_eq!(
        Step::find_or_fail(step.id).await?.explanation_status,
        Some(ExplanationStatus::Generating)
    );
    queue.assert_pushed_where::<ExplainStep>(|job| job.step.id == step.id && job.model == "opus");

    Ok(())
}

#[laravel::test]
async fn only_the_models_the_agent_offers_can_be_picked(app: Application) -> laravel::Result<()> {
    let (review, _round, step) = open_review(StepKind::Symbol).await?;
    let queue = queue::fake();

    app.post(explanation_url(&review, &step))
        .from(&format!("/reviews/{}/steps/{}", review.id, step.id))
        .form([("model", "gpt-4")])
        .await
        .assert_redirect_back_with_errors(&["model"])
        .assert_invalid_messages(&[("model", "Escolha um modelo da lista.")]);

    assert_eq!(Step::find_or_fail(step.id).await?.explanation_status, None);
    queue.assert_nothing_pushed();

    Ok(())
}

#[laravel::test]
async fn some_steps_cannot_be_explained(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();

    for kind in [StepKind::Moved, StepKind::Generated] {
        let (review, _round, step) = open_review(kind).await?;

        app.post(explanation_url(&review, &step))
            .form([("model", "sonnet")])
            .await
            .assert_status(409);
    }

    let (review, mut round, mut step) = open_review(StepKind::Symbol).await?;
    update!(step {
        explanation_status: ExplanationStatus::Generating
    })
    .await?;

    app.post(explanation_url(&review, &step))
        .form([("model", "sonnet")])
        .await
        .assert_status(409);

    update!(step {
        explanation_status: ExplanationStatus::Failed
    })
    .await?;
    update!(round {
        status: RoundStatus::Closed
    })
    .await?;

    app.post(explanation_url(&review, &step))
        .form([("model", "sonnet")])
        .await
        .assert_status(409);

    queue.assert_nothing_pushed();

    Ok(())
}

#[laravel::test]
async fn explaining_sends_the_diff_the_code_around_it_and_what_it_depends_on(app: Application) -> laravel::Result<()> {
    let (_git, repository) = repository_with_feature().await;
    let (review, round) = analyzed_review(&app, &repository).await?;
    let mut helper = step_named(&round, "helper").await?;
    let one = step_named(&round, "one").await?;

    let helper_explanation = Explanation {
        model: Some("haiku".to_owned()),
        summary: "Passa a somar um.".to_owned(),
        changes: Vec::new(),
        impacts: Vec::new(),
        conventions: None,
    };
    update!(helper {
        explanation: Some(helper_explanation),
        explanation_status: ExplanationStatus::Ready,
    })
    .await?;

    let processes = process::fake().with(
        "*claude *",
        answer(json!({
            "summary": "`one` passa a usar `helper`.",
            "changes": { "D1": "Tira o valor fixo.", "I1": "Chama `helper` com 1." },
            "impacts": ["Quem chama `one` recebe 2 em vez de 1.", " "],
        })),
    );

    explanations::explain(one.clone(), "sonnet").await?;

    processes.assert_ran_where(|process| {
        let prompt = input(process);
        let schema: Value = serde_json::from_str(&option(process, "--json-schema").unwrap_or_default()).unwrap();
        let denied = option(process, "--disallowedTools").unwrap_or_default();

        prompt.contains("- Símbolo: `one` (function)")
            && prompt.contains("[D1]\n-    1\n[I1]\n+    helper(1)\n")
            && prompt.contains("- D1: deleção, linha 46 de src/lib.rs (versão antiga)")
            && prompt.contains("- Passo 2, `helper` (src/lib.rs): Passa a somar um.")
            && prompt.contains("   46 |     helper(1)\n")
            && prompt.contains("Este passo tem 2 linhas alteradas: responda com uma frase no resumo")
            && prompt.contains("   30 | // line 30\n")
            && !prompt.contains("// line 29\n")
            && prompt.contains(round.head_ref.as_deref().unwrap_or("?"))
            && option(process, "--model").as_deref() == Some("sonnet")
            && schema["properties"]["changes"]["required"] == json!(["D1", "I1"])
            && schema["properties"]["summary"]["maxLength"] == json!(200)
            && schema["properties"]["impacts"]["maxItems"] == json!(1)
            && process.path() == std::path::Path::new(&repository.path)
            && denied.split(',').any(|tool| tool == "Edit")
    });

    let one = Step::find_or_fail(one.id).await?;

    assert_eq!(one.explanation_status, Some(ExplanationStatus::Ready));
    assert_eq!(
        one.explanation,
        Some(Explanation {
            model: Some("sonnet".to_owned()),
            summary: "`one` passa a usar `helper`.".to_owned(),
            changes: vec![
                ChangeNote {
                    kind: LineChange::Deletion,
                    file_path: "src/lib.rs".to_owned(),
                    start: 46,
                    end: 46,
                    explanation: "Tira o valor fixo.".to_owned(),
                },
                ChangeNote {
                    kind: LineChange::Insertion,
                    file_path: "src/lib.rs".to_owned(),
                    start: 46,
                    end: 46,
                    explanation: "Chama `helper` com 1.".to_owned(),
                },
            ],
            impacts: vec!["Quem chama `one` recebe 2 em vez de 1.".to_owned()],
            conventions: None,
        })
    );

    app.get(format!("/reviews/{}/steps/{}", review.id, one.id))
        .await
        .assert_inertia()
        .component("Steps/Show")
        .equals("step.explanation_status", "ready")
        .equals("explanation.summary", "`one` passa a usar `helper`.")
        .has_count("explanation.changes", 2)
        .equals("models.0.id", "sonnet");

    Ok(())
}

#[laravel::test]
async fn a_failed_explanation_keeps_the_reason(app: Application) -> laravel::Result<()> {
    let (_git, repository) = repository_with_feature().await;
    let (_review, round) = analyzed_review(&app, &repository).await?;
    let step = step_named(&round, "helper").await?;

    let _processes = process::fake().with(
        "*claude *",
        process::result()
            .output(format!(
                "{}\n",
                json!({
                    "type": "result", "subtype": "error_during_execution", "is_error": true,
                    "result": null, "errors": ["Limite de uso atingido."],
                })
            ))
            .exit_code(1),
    );

    app.job(ExplainStep {
        step: step.clone(),
        model: "sonnet".to_owned(),
    })
    .await
    .assert_succeeded();

    let step = Step::find_or_fail(step.id).await?;
    assert_eq!(step.explanation_status, Some(ExplanationStatus::Failed));
    assert_eq!(step.explanation_error.as_deref(), Some("Limite de uso atingido."));

    Ok(())
}

#[laravel::test]
async fn what_was_asked_goes_with_the_step(app: Application) -> laravel::Result<()> {
    let (_git, repository) = repository_with_feature().await;
    let (mut review, round) = analyzed_review(&app, &repository).await?;
    let step = step_named(&round, "helper").await?;
    let request = |text: String| Request {
        text,
        sent_at: laravel::now().into(),
    };
    let intent = Intent {
        requests: vec![request("Some um no helper".to_owned()), request("x".repeat(50_000))],
        plan: Some("1. Mudar `helper`".to_owned()),
        skills: Vec::new(),
        left_out: 0,
    };
    update!(review { intent: Some(intent) }).await?;

    let processes = process::fake().with(
        "*claude *",
        answer(json!({ "summary": "Soma um.", "changes": { "D1": "", "I1": "" }, "impacts": [] })),
    );

    explanations::explain(step, "sonnet").await?;

    processes.assert_ran_where(|process| {
        let prompt = input(process);

        prompt.contains("Some um no helper")
            && prompt.contains("1. Mudar `helper`")
            && prompt.contains("[...cortado pelo painel]")
            && prompt.len() < 15_000
    });

    Ok(())
}
