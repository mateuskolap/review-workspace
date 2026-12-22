mod support;

use std::path::Path;
use std::process::Command;

use app::http::handlers::reviews;
use app::jobs::{AnalyzeAdherence, AnalyzeRound, EvaluateRequests};
use app::models::{
    ChangeRequest, Decision, Evaluation, EvaluationStatus, Repository, RequestStatus, Review, ReviewRound,
    ReviewStatus, RoundStatus, Step,
};
use app::requests;
use laravel::model::{create, update};
use laravel::process::{self, Invocation};
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;
use support::{GitRepository, real_git};

const SESSION: &str = "5b1f0c7e-4d2a-4a8e-9f3b-0c1d2e3f4a5b";

const CART: &str = "pub fn total() -> u8 {\n    2\n}\n\npub fn discount() -> u8 {\n    1\n}\n";
const FIXED_CART: &str = "pub fn total() -> u16 {\n    2\n}\n\npub fn discount() -> u8 {\n    1\n}\n";

struct Fixture {
    git: GitRepository,
    review: Review,
}

/// A review of `feature`, which adds `total` and `discount`: a change was asked for in the first, and the second is
/// `discount`'s decision.
async fn reviewed(app: &Application, discount: Decision) -> laravel::Result<Fixture> {
    let git = GitRepository::new().await;
    git.git(&["switch", "--create", "feature"]).await;
    git.commit_files("Add the cart", &[("src/cart.rs", CART)]).await;
    let repository = create!(Repository {
        name: "project",
        path: git.path(),
        default_branch: "main",
    })
    .await?;

    app.post("/reviews")
        .form([
            ("repository_id", repository.id.to_string().as_str()),
            ("base", "main"),
            ("head", "feature"),
            ("model", "haiku"),
        ])
        .await;

    let mut review = Review::query().first_or_fail().await?;
    update!(review {
        agent_session_id: SESSION
    })
    .await?;
    let fixture = Fixture { git, review };

    fixture
        .decide(app, 1, "total", Decision::ChangeRequested, "Devolva u16.")
        .await?;
    fixture.decide(app, 1, "discount", discount, "Não precisa.").await?;

    Ok(fixture)
}

impl Fixture {
    fn url(&self, path: &str) -> String {
        format!("/reviews/{}{path}", self.review.id)
    }

    async fn round(&self, number: u32) -> laravel::Result<ReviewRound> {
        self.review
            .rounds()
            .filter(ReviewRound::number.eq(number))
            .first_or_fail()
            .await
    }

    async fn step(&self, round: u32, symbol: &str) -> laravel::Result<Step> {
        self.round(round)
            .await?
            .steps()
            .filter(Step::symbol_name.eq(symbol))
            .first_or_fail()
            .await
    }

    async fn decide(
        &self,
        app: &Application,
        round: u32,
        symbol: &str,
        decision: Decision,
        body: &str,
    ) -> laravel::Result<()> {
        let step = self.step(round, symbol).await?;
        let decision = serde_json::to_value(decision)?;

        app.put(self.url(&format!("/steps/{}/decision", step.id)))
            .form([("decision", decision.as_str().unwrap_or_default()), ("body", body)])
            .await
            .assert_redirect_to_route(reviews::steps::show, (&self.review, &step));

        Ok(())
    }

    async fn send(&self, app: &Application) -> TestResponse {
        app.post(self.url("/batch"))
            .from(&self.url("/batch"))
            .form([("body", "Corrija o total.")])
            .await
    }

    async fn post(&self, app: &Application, path: &str) -> TestResponse {
        app.post(self.url(path)).from(&self.url("/batch")).await
    }

    async fn rule(&self, app: &Application, request: &ChangeRequest, status: &str) -> TestResponse {
        app.put(self.url(&format!("/change-requests/{}", request.id)))
            .from(&self.url(""))
            .form([("status", status)])
            .await
    }

    /// Sends the batch to an agent that commits `files`, and has `verdicts` as the opinion on the requests.
    async fn agent_commits(&self, app: &Application, files: &[(&str, &str)], verdicts: Value) {
        let _processes = process::fake()
            .with("git *", real_git)
            .with("*claude *", self.agent(files, true, verdicts));

        self.send(app).await;
    }

    /// Claude Code as it applies a batch, writing `files`, or as it evaluates the requests.
    fn agent(
        &self,
        files: &[(&str, &str)],
        commits: bool,
        verdicts: Value,
    ) -> impl Fn(&Invocation) -> process::FakeResult + Send + Sync + 'static {
        let root = self.git.root().to_owned();
        let files: Vec<(String, String)> = files
            .iter()
            .map(|(path, contents)| ((*path).to_owned(), (*contents).to_owned()))
            .collect();

        move |process| {
            if is_evaluation(process) {
                return process::result().output(evaluated(&verdicts));
            }

            for (path, contents) in &files {
                std::fs::write(root.join(path), contents).expect("the file");
            }

            if commits {
                commit(&root);
            }

            process::result().output(format!(
                "{}\n{}\n",
                json!({ "type": "system", "subtype": "init", "session_id": SESSION }),
                json!({
                    "type": "result", "subtype": "success", "is_error": false, "session_id": SESSION,
                    "result": "1. Troquei por u16.",
                })
            ))
        }
    }
}

fn commit(root: &Path) {
    let status = Command::new("git")
        .args(["-c", "user.name=Agent", "-c", "user.email=agent@example.com"])
        .args([
            "commit",
            "--quiet",
            "--all",
            "--allow-empty",
            "--message",
            "Fix the total",
        ])
        .current_dir(root)
        .status()
        .expect("git to start");

    assert!(status.success());
}

fn arguments(process: &Invocation) -> Vec<String> {
    process
        .arguments()
        .iter()
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect()
}

fn is_evaluation(process: &Invocation) -> bool {
    input(process).contains("Diga se cada pedido foi atendido")
}

fn input(process: &Invocation) -> String {
    String::from_utf8_lossy(process.input().unwrap_or_default()).into_owned()
}

fn evaluated(verdicts: &Value) -> String {
    let output = json!({ "requests": verdicts });

    format!(
        "{}\n",
        json!({
            "type": "result", "subtype": "success", "is_error": false, "session_id": "s1",
            "result": output.to_string(), "structured_output": output,
        })
    )
}

fn met(request: u32) -> Value {
    json!({ "request": request, "addressed": true, "note": "Agora devolve u16.", "steps": [1] })
}

fn unmet(request: u32) -> Value {
    json!({ "request": request, "addressed": false, "note": "A função continua lá.", "steps": [] })
}

async fn change_requests() -> laravel::Result<Vec<ChangeRequest>> {
    ChangeRequest::query().order_by(ChangeRequest::id).get().await
}

#[laravel::test]
async fn once_the_agent_commits_the_next_round_shows_only_what_changed(app: Application) -> laravel::Result<()> {
    let fixture = reviewed(&app, Decision::Approved).await?;
    let first = fixture.round(1).await?;

    fixture
        .agent_commits(&app, &[("src/cart.rs", FIXED_CART)], json!([met(1)]))
        .await;

    let second = fixture.round(2).await?;
    let steps = second.steps().get().await?;

    assert_eq!(second.status, RoundStatus::InReview);
    assert_eq!(second.base_ref, first.head_ref);
    assert_eq!(second.head_ref, Some(fixture.git.rev_parse("feature").await));
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].symbol_name.as_deref(), Some("total"));
    assert_eq!(steps[0].decision, Decision::Pending);

    app.get(fixture.url(""))
        .await
        .assert_inertia()
        .equals("round.number", 2)
        .has_count("rounds", 2)
        .has_count("files", 1)
        .has_count("requests", 1)
        .equals("requests.0.status", "addressed")
        .equals("requests.0.evaluation.steps", json!([steps[0].id]))
        .equals("requests.0.step.symbol_name", "total")
        .equals("requests.0.round.number", 1);

    // The first round is still there to read...
    app.get(fixture.url("?round=1"))
        .await
        .assert_inertia()
        .equals("round.number", 1)
        .has_count("steps", 2)
        .has_count("requests", 0);
    app.get(fixture.url("?round=3")).await.assert_not_found();
    app.get(fixture.url("/batch?round=1"))
        .await
        .assert_inertia()
        .equals("round.number", 1)
        .has_count("deliveries", 1);

    Ok(())
}

#[laravel::test]
async fn the_ai_checks_each_request_against_what_changed(app: Application) -> laravel::Result<()> {
    let fixture = reviewed(&app, Decision::RevertRequested).await?;
    let processes = process::fake().with("git *", real_git).with(
        "*claude *",
        fixture.agent(&[("src/cart.rs", FIXED_CART)], true, json!([unmet(2), met(1)])),
    );

    fixture.send(&app).await;

    processes.assert_ran_where(|process| {
        let (prompt, arguments) = (input(process), arguments(process));

        is_evaluation(process)
            && [
                "### Pedido 1: `total`, em src/cart.rs",
                "Devolva u16.",
                "### Pedido 2: `discount`, em src/cart.rs",
                "Tipo: reversão",
                "<lote>\nCorrija o total.\n</lote>",
                "1. Troquei por u16.",
                "+pub fn total() -> u16 {",
            ]
            .iter()
            .all(|expected| prompt.contains(expected))
            // The model picked when the review was opened, and nothing that edits or runs commands...
            && arguments.windows(2).any(|pair| pair == ["--model", "haiku"])
            && arguments.windows(2).any(|pair| pair == ["--tools", "Read,Grep,Glob"])
            && !arguments.contains(&"--resume".to_owned())
    });

    let requests = change_requests().await?;
    let second = fixture.round(2).await?;

    assert_eq!(second.evaluation_status, Some(EvaluationStatus::Ready));
    assert_eq!(
        requests.iter().map(|request| request.status).collect::<Vec<_>>(),
        [RequestStatus::Addressed, RequestStatus::NotAddressed]
    );
    assert_eq!(requests[1].evaluated_in_round_id, Some(second.id));
    assert_eq!(
        requests[1].evaluation,
        Some(Evaluation {
            model: "haiku".to_owned(),
            addressed: false,
            note: "A função continua lá.".to_owned(),
            steps: Vec::new(),
        })
    );

    Ok(())
}

#[laravel::test]
async fn a_request_that_was_not_met_goes_in_the_next_batch(app: Application) -> laravel::Result<()> {
    let fixture = reviewed(&app, Decision::RevertRequested).await?;
    fixture
        .agent_commits(&app, &[("src/cart.rs", FIXED_CART)], json!([met(1), unmet(2)]))
        .await;
    fixture.decide(&app, 2, "total", Decision::Approved, "").await?;

    // It keeps the review from being completed...
    fixture
        .post(&app, "/closure")
        .await
        .assert_redirect_back_with_errors(&["batch"]);

    let response = app.get(fixture.url("/batch")).await;
    let body = response
        .assert_inertia()
        .has_count("requests", 1)
        .prop("body")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let base = &fixture.git.rev_parse("main").await[..7];

    for expected in [
        "## Pedidos de antes, ainda não atendidos",
        "1. `discount`, em src/cart.rs",
        &format!("Desfaça a mudança, deixando o código como era no commit {base}."),
        "   Não precisa.\n   O que falta: A função continua lá.",
    ] {
        assert!(body.contains(expected), "{expected:?} is missing from:\n{body}");
    }
    assert!(!body.contains("`total`"));

    // ...and the round after that batch checks it again.
    let without_discount = "pub fn total() -> u16 {\n    2\n}\n";
    fixture
        .agent_commits(&app, &[("src/cart.rs", without_discount)], json!([met(1)]))
        .await;

    let third = fixture.round(3).await?;
    let requests = change_requests().await?;

    assert_eq!(requests[1].status, RequestStatus::Addressed);
    assert_eq!(requests[1].evaluated_in_round_id, Some(third.id));
    assert_ne!(requests[0].evaluated_in_round_id, Some(third.id));

    // The second round still tells what became of both, and the third of the one it answered for...
    for (round, count) in [(2, 2), (3, 1)] {
        app.get(fixture.url(&format!("?round={round}")))
            .await
            .assert_inertia()
            .has_count("requests", count);
    }

    Ok(())
}

#[laravel::test]
async fn the_reviewer_has_the_last_word_on_a_request(app: Application) -> laravel::Result<()> {
    let fixture = reviewed(&app, Decision::Approved).await?;
    let pending = change_requests().await?.remove(0);

    // The agent doesn't have it yet...
    fixture.rule(&app, &pending, "dismissed").await.assert_status(409);

    fixture
        .agent_commits(&app, &[("src/cart.rs", FIXED_CART)], json!([unmet(1)]))
        .await;
    let request = change_requests().await?.remove(0);

    fixture
        .rule(&app, &request, "pending")
        .await
        .assert_invalid(&["status"]);
    fixture
        .rule(&app, &request, "addressed")
        .await
        .assert_redirect_to_route(reviews::show, &fixture.review);
    assert_eq!(change_requests().await?[0].status, RequestStatus::Addressed);

    // Asking the AI again doesn't undo it...
    let processes = process::fake()
        .with("git *", real_git)
        .with("*claude *", evaluated(&json!([unmet(1)])));
    app.post(fixture.url("/evaluation"))
        .from(&fixture.url(""))
        .form([("model", "sonnet")])
        .await
        .assert_redirect_to_route(reviews::show, &fixture.review);

    processes.assert_not_ran("*claude *");
    assert_eq!(change_requests().await?[0].status, RequestStatus::Addressed);

    // Another review has no say in it...
    let other = Review::factory().create().await?;
    app.put(format!("/reviews/{}/change-requests/{}", other.id, request.id))
        .form([("status", "dismissed")])
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn requests_without_an_evaluation_keep_the_round_open(app: Application) -> laravel::Result<()> {
    let fixture = reviewed(&app, Decision::Approved).await?;

    // The answer leaves the request out...
    fixture
        .agent_commits(&app, &[("src/cart.rs", FIXED_CART)], json!([]))
        .await;
    fixture.decide(&app, 2, "total", Decision::Approved, "").await?;

    let second = fixture.round(2).await?;
    assert_eq!(second.evaluation_status, Some(EvaluationStatus::Failed));
    assert!(second.evaluation_error.is_some());
    assert_eq!(change_requests().await?[0].status, RequestStatus::Sent);

    for path in ["/closure", "/batch"] {
        app.post(fixture.url(path))
            .from(&fixture.url("/batch"))
            .form([("body", "Corrija.")])
            .await
            .assert_invalid(&["batch"]);
    }

    let queue = queue::fake();
    app.post(fixture.url("/evaluation"))
        .from(&fixture.url(""))
        .form([("model", "sonnet")])
        .await;
    queue.assert_pushed_where::<EvaluateRequests>(|job| job.round.id == second.id && job.model == "sonnet");

    // One at a time...
    app.post(fixture.url("/evaluation"))
        .form([("model", "sonnet")])
        .await
        .assert_status(409);

    let _processes = process::fake()
        .with("git *", real_git)
        .with("*claude *", evaluated(&json!([met(1)])));
    requests::evaluate(fixture.round(2).await?, "sonnet").await?;
    fixture.post(&app, "/closure").await;

    assert_eq!(
        Review::find_or_fail(fixture.review.id).await?.status,
        ReviewStatus::Completed
    );

    Ok(())
}

#[laravel::test]
async fn a_completed_review_opens_again_with_new_commits(app: Application) -> laravel::Result<()> {
    let fixture = reviewed(&app, Decision::Approved).await?;
    fixture
        .agent_commits(&app, &[("src/cart.rs", FIXED_CART)], json!([met(1)]))
        .await;
    fixture.decide(&app, 2, "total", Decision::Approved, "").await?;

    // The current round comes first...
    fixture.post(&app, "/rounds").await.assert_status(409);

    fixture
        .post(&app, "/closure")
        .await
        .assert_redirect_to(fixture.url("/batch?round=2"));

    assert_eq!(fixture.round(2).await?.status, RoundStatus::Closed);
    app.get("/reviews?status=completed")
        .await
        .assert_inertia()
        .has_count("reviews", 1)
        .equals("completed", 1)
        .equals("open", 0);
    fixture.post(&app, "/closure").await.assert_status(409);

    fixture
        .post(&app, "/rounds")
        .await
        .assert_redirect_back_with_errors(&["round"]);

    fixture
        .git
        .commit_files("Document the cart", &[("README.md", "# Cart\n")])
        .await;
    app.get(fixture.url("")).await.assert_inertia().equals("has_news", true);
    fixture
        .post(&app, "/rounds")
        .await
        .assert_redirect_to_route(reviews::show, &fixture.review);

    let third = fixture.round(3).await?;
    assert_eq!(third.steps().first_or_fail().await?.file_path, "README.md");
    assert_eq!(third.evaluation_status, None);
    assert_eq!(
        Review::find_or_fail(fixture.review.id).await?.status,
        ReviewStatus::Open
    );

    Ok(())
}

#[laravel::test]
async fn what_the_agent_leaves_uncommitted_holds_the_next_round(app: Application) -> laravel::Result<()> {
    let fixture = reviewed(&app, Decision::Approved).await?;
    fixture.git.write("notes.md", "Draft\n");
    let _processes = process::fake().with("git *", real_git).with(
        "*claude *",
        fixture.agent(&[("src/cart.rs", FIXED_CART)], false, json!([met(1)])),
    );

    fixture.send(&app).await;
    assert_eq!(fixture.review.rounds().count().await?, 1);

    // What was already uncommitted before the batch isn't the agent's, so it holds nothing...
    let _processes = process::fake()
        .with("git *", real_git)
        .with("*claude *", fixture.agent(&[], true, json!([met(1)])));
    fixture.post(&app, "/commit-request").await;

    let second = fixture.round(2).await?;
    assert_eq!(second.uncommitted_files.to_vec(), ["notes.md"]);
    assert_eq!(change_requests().await?[0].status, RequestStatus::Addressed);

    Ok(())
}

#[laravel::test]
async fn without_commits_the_batch_goes_again_or_the_reviewer_gives_up_on_it(app: Application) -> laravel::Result<()> {
    let fixture = reviewed(&app, Decision::Approved).await?;
    let _processes = process::fake()
        .with("git *", real_git)
        .with("*claude *", fixture.agent(&[], false, json!([])));

    fixture.send(&app).await;

    app.get(fixture.url("/batch"))
        .await
        .assert_inertia()
        .has_count("rounds", 1)
        .equals("has_news", false);
    fixture
        .post(&app, "/rounds")
        .await
        .assert_redirect_back_with_errors(&["round"]);
    fixture
        .send(&app)
        .await
        .assert_redirect_to(fixture.url("/batch?round=1"));

    fixture
        .post(&app, "/closure")
        .await
        .assert_redirect_back_with_errors(&["batch"]);

    let request = change_requests().await?.remove(0);
    fixture.rule(&app, &request, "dismissed").await;

    // Commits nobody reviewed keep it open too...
    fixture
        .git
        .commit_files("Fix the total", &[("src/cart.rs", FIXED_CART)])
        .await;
    fixture
        .post(&app, "/closure")
        .await
        .assert_redirect_back_with_errors(&["batch"]);

    fixture.git.git(&["reset", "--hard", "HEAD~1"]).await;
    fixture
        .post(&app, "/closure")
        .await
        .assert_redirect_to(fixture.url("/batch?round=1"));
    assert_eq!(
        Review::find_or_fail(fixture.review.id).await?.status,
        ReviewStatus::Completed
    );

    Ok(())
}

#[laravel::test]
async fn a_review_of_a_remote_branch_goes_on_with_the_local_one(app: Application) -> laravel::Result<()> {
    let origin = GitRepository::new().await;
    origin.git(&["switch", "--create", "feature"]).await;
    origin.commit_files("Add the cart", &[("src/cart.rs", CART)]).await;
    origin.git(&["switch", "main"]).await;
    let clone = GitRepository::clone_of(&origin, "clone").await;
    let repository = create!(Repository {
        name: "clone",
        path: clone.path(),
        default_branch: "main",
    })
    .await?;

    app.post("/reviews")
        .form([
            ("repository_id", repository.id.to_string().as_str()),
            ("base", "main"),
            ("head", "origin/feature"),
        ])
        .await;

    let review = Review::query().first_or_fail().await?;
    update!(ReviewRound::query() {
        status: RoundStatus::Closed
    })
    .await?;
    let has_news = async |expected: bool| {
        app.get(format!("/reviews/{}", review.id))
            .await
            .assert_inertia()
            .equals("has_news", expected);
    };

    has_news(false).await;

    // A local branch left behind has nothing new...
    clone.git(&["switch", "--create", "feature", "main"]).await;
    has_news(false).await;

    clone.git(&["reset", "--hard", "origin/feature"]).await;
    clone
        .commit_files("Fix the total", &[("src/cart.rs", FIXED_CART)])
        .await;
    has_news(true).await;

    let queue = queue::fake();
    app.post(format!("/reviews/{}/rounds", review.id)).await;
    let head = clone.rev_parse("feature").await;

    queue
        .assert_pushed_where::<AnalyzeRound>(|job| job.round.number == 2 && job.round.head_ref.as_ref() == Some(&head));

    Ok(())
}

#[laravel::test]
async fn only_the_first_round_is_compared_with_what_was_asked_in_the_session(app: Application) -> laravel::Result<()> {
    let fixture = reviewed(&app, Decision::Approved).await?;
    let mut review = fixture.review.clone();
    let intent = app::models::Intent {
        requests: Vec::new(),
        plan: None,
        skills: Vec::new(),
        left_out: 0,
    };
    update!(review { intent: Some(intent) }).await?;

    fixture
        .agent_commits(&app, &[("src/cart.rs", FIXED_CART)], json!([met(1)]))
        .await;

    let queue = queue::fake();
    assert_eq!(fixture.round(2).await?.adherence_status, None);
    app.post(fixture.url("/adherence"))
        .form([("model", "haiku")])
        .await
        .assert_status(409);
    queue.assert_not_pushed::<AnalyzeAdherence>();

    Ok(())
}

#[laravel::test]
async fn the_chat_about_the_review_learns_of_the_new_round(app: Application) -> laravel::Result<()> {
    let fixture = reviewed(&app, Decision::Approved).await?;
    let answer = || {
        format!(
            "{}\n{}",
            json!({ "type": "system", "subtype": "init", "session_id": "s1" }),
            evaluated(&json!([]))
        )
    };
    let ask = async |question: &str| {
        app.post(fixture.url("/messages"))
            .from(&fixture.url(""))
            .form([("content", question), ("model", "haiku")])
            .await;
    };

    {
        let _processes = process::fake().with("git *", real_git).with("*claude *", answer());
        ask("O que mudou?").await;
    }

    app.travel(1.minutes());
    fixture
        .agent_commits(&app, &[("src/cart.rs", FIXED_CART)], json!([met(1)]))
        .await;
    app.travel(1.minutes());

    let processes = process::fake().with("git *", real_git).with("*claude *", answer());
    ask("E agora?").await;
    ask("Só isso?").await;

    processes.assert_ran_where(|process| {
        let prompt = input(process);

        prompt.contains("E agora?")
            && prompt.contains("- Rodada: 2")
            && arguments(process).contains(&"--resume".to_owned())
    });
    processes.assert_ran_where(|process| input(process).starts_with("Só isso?"));

    Ok(())
}
