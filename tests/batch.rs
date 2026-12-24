mod support;

use std::path::Path;

use app::agents::ActivityKind;
use app::http::handlers::repositories;
use app::http::handlers::reviews::batch;
use app::jobs::Deliver;
use app::models::{
    ChangeRequest, ChangeType, Decision, Delivery, DeliveryKind, DeliveryStatus, Repository, RequestKind,
    RequestStatus, Review, ReviewRound, ReviewStatus, ReviewedAgent, RoundStatus, Source, SourceType, Step, StepKind,
    SymbolKind,
};
use laravel::model::{create, update};
use laravel::process::{self, Invocation};
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;
use support::{GitRepository, real_git};

/// The session that wrote the code.
const SESSION: &str = "5b1f0c7e-4d2a-4a8e-9f3b-0c1d2e3f4a5b";

struct Fixture {
    git: GitRepository,
    review: Review,
    round: ReviewRound,
    /// Approved, with a change asked for, and with a revert asked for.
    steps: Vec<Step>,
}

/// A review of `feature`, checked out in the repository, with every step of its round decided.
async fn decided_review() -> laravel::Result<Fixture> {
    let git = GitRepository::new().await;
    let base = git.rev_parse("HEAD").await;
    git.git(&["switch", "--create", "feature"]).await;
    git.commit_files("Add the cart", &[("src/cart.rs", "pub fn total() -> u8 {\n    2\n}\n")])
        .await;
    let head = git.rev_parse("HEAD").await;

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
    let review = create!(Review {
        repository: &repository,
        source_type: SourceType::Branches,
        source,
        agent: ReviewedAgent::ClaudeCode,
        agent_session_id: SESSION,
    })
    .await?;
    let round = create!(ReviewRound {
        review: &review,
        number: 1u32,
        base_ref: base,
        head_ref: head,
        diff_snapshot: "",
        status: RoundStatus::InReview,
    })
    .await?;

    let mut steps = Vec::new();

    for (name, decision) in [
        ("one", Decision::Approved),
        ("total", Decision::ChangeRequested),
        ("discount", Decision::RevertRequested),
    ] {
        steps.push(
            create!(Step {
                round: &round,
                position: steps.len() as u32 + 1,
                kind: StepKind::Symbol,
                language: "rust",
                file_path: "src/cart.rs",
                symbol_name: name,
                symbol_kind: SymbolKind::Function,
                change_type: ChangeType::Modified,
                diff: "@@ -10,3 +10,4 @@\n fn run() {\n-    1\n+    2;\n+    3\n }\n",
                lines_changed: 3u32,
                decision,
            })
            .await?,
        );
    }

    create!(ChangeRequest {
        step: &steps[1],
        kind: RequestKind::Change,
        body: "Devolva um Result.\nSem unwrap.",
    })
    .await?;
    create!(ChangeRequest {
        step: &steps[2],
        kind: RequestKind::Revert,
        body: None::<String>,
    })
    .await?;

    Ok(Fixture {
        git,
        review,
        round,
        steps,
    })
}

impl Fixture {
    fn url(&self) -> String {
        format!("/reviews/{}/batch", self.review.id)
    }

    /// Where the actions of the page lead: the same page, pinned to the round.
    fn end_url(&self) -> String {
        format!("{}?round=1", self.url())
    }

    fn commit_url(&self) -> String {
        format!("/reviews/{}/commit-request", self.review.id)
    }

    async fn send(&self, app: &Application, fields: &[(&str, &str)]) -> TestResponse {
        app.post(self.url()).from(&self.url()).form(fields).await
    }

    async fn round_status(&self) -> laravel::Result<RoundStatus> {
        Ok(ReviewRound::find_or_fail(self.round.id).await?.status)
    }

    /// Hands the round's batch to the agent, as it was before the agent does anything.
    async fn sent(&mut self, status: DeliveryStatus) -> laravel::Result<Delivery> {
        let round = &mut self.round;
        update!(round {
            status: RoundStatus::BatchSent
        })
        .await?;

        create!(Delivery {
            round: &self.round,
            kind: DeliveryKind::Batch,
            body: "Corrija o total.",
            model: "opus",
            status,
            uncommitted_before: vec!["notes.md".to_owned()],
        })
        .await
    }
}

async fn request_statuses() -> laravel::Result<Vec<RequestStatus>> {
    let requests = ChangeRequest::query().order_by(ChangeRequest::id).get().await?;

    Ok(requests.into_iter().map(|request| request.status).collect())
}

fn stream(lines: &[Value]) -> String {
    lines.iter().map(|line| format!("{line}\n")).collect()
}

/// What Claude Code prints as it edits a file and ends.
fn applied(root: &Path) -> String {
    stream(&[
        json!({ "type": "system", "subtype": "init", "session_id": SESSION }),
        json!({
            "type": "assistant",
            "message": { "content": [{
                "type": "tool_use", "id": "t1", "name": "Edit",
                "input": { "file_path": root.join("src/cart.rs") },
            }] },
        }),
        json!({
            "type": "user",
            "message": { "content": [{ "type": "tool_result", "tool_use_id": "t1", "content": "ok" }] },
        }),
        json!({
            "type": "result", "subtype": "success", "is_error": false, "session_id": SESSION,
            "result": "1. Troquei por Result.",
        }),
    ])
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

fn input(process: &Invocation) -> String {
    String::from_utf8_lossy(process.input().unwrap_or_default()).into_owned()
}

#[laravel::test]
async fn the_page_sums_up_the_round_and_writes_the_batch(app: Application) -> laravel::Result<()> {
    let fixture = decided_review().await?;
    fixture.git.write("notes.md", "Draft\n");
    let base = &fixture.git.rev_parse("main").await[..7];

    let response = app.get(&route!(batch::show, &fixture.review)?).await;
    response
        .assert_ok()
        .assert_inertia()
        .component("Reviews/Batch")
        .has_count("steps", 3)
        .has_count("requests", 2)
        .has_count("deliveries", 0)
        .equals("destination.branch", "feature")
        .equals("destination.folder", fixture.git.path())
        .equals("destination.uncommitted_files", json!(["notes.md"]));

    let body = response
        .assert_inertia()
        .prop("body")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();

    for expected in [
        "1. `total`, em src/cart.rs, linhas 11 a 12\n   Devolva um Result.\n   Sem unwrap.\n",
        &format!("deixando o código como era no commit {base}"),
        "2. `discount`, em src/cart.rs, linhas 11 a 12\n",
        "Commite as correções na branch `feature`, seguindo as convenções de commit do repositório",
        "que não são suas. Não as inclua nos commits nem as desfaça: `notes.md`.",
    ] {
        assert!(body.contains(expected), "{expected:?} is missing from:\n{body}");
    }
    assert!(!body.contains("`one`"));

    Ok(())
}

#[laravel::test]
async fn sending_resumes_the_session_that_wrote_the_code_with_leave_to_edit(app: Application) -> laravel::Result<()> {
    let fixture = decided_review().await?;
    let processes = process::fake().with("*claude *", applied(fixture.git.root()));

    fixture
        .send(&app, &[("body", "Corrija o total."), ("model", "opus")])
        .await
        .assert_redirect_to(fixture.end_url());

    processes.assert_ran_where(|process| {
        option(process, "--resume").as_deref() == Some(SESSION)
            && option(process, "--permission-mode").as_deref() == Some("acceptEdits")
            && option(process, "--tools").as_deref() == Some("default")
            && option(process, "--disallowedTools").is_none()
            && option(process, "--model").as_deref() == Some("opus")
            && process.timeout() == Some(60.minutes().into())
            && process.path() == fixture.git.root()
            && input(process) == "Corrija o total."
    });

    let delivery = Delivery::query().first_or_fail().await?;

    assert_eq!(
        (delivery.kind, delivery.status),
        (DeliveryKind::Batch, DeliveryStatus::Done)
    );
    assert_eq!(delivery.content, "1. Troquei por Result.");
    assert_eq!(
        (delivery.events[0].kind, delivery.events[0].detail.as_str()),
        (ActivityKind::Edit, "src/cart.rs")
    );
    assert_eq!(fixture.round_status().await?, RoundStatus::BatchSent);
    assert_eq!(request_statuses().await?, [RequestStatus::Sent, RequestStatus::Sent]);

    Ok(())
}

#[laravel::test]
async fn without_a_model_the_agent_uses_its_own(app: Application) -> laravel::Result<()> {
    let fixture = decided_review().await?;
    let processes = process::fake().with("*claude *", applied(fixture.git.root()));

    fixture.send(&app, &[("body", "Corrija o total.")]).await;

    processes.assert_ran_where(|process| {
        option(process, "--resume").as_deref() == Some(SESSION) && option(process, "--model").is_none()
    });

    Ok(())
}

#[laravel::test]
async fn pending_steps_and_doubts_keep_the_round_open(app: Application) -> laravel::Result<()> {
    let mut fixture = decided_review().await?;
    let queue = queue::fake();

    for decision in [Decision::Pending, Decision::Doubt] {
        let step = &mut fixture.steps[0];
        update!(step { decision }).await?;

        fixture
            .send(&app, &[("body", "Corrija o total.")])
            .await
            .assert_invalid(&["batch"]);
    }

    assert_eq!(fixture.round_status().await?, RoundStatus::InReview);
    queue.assert_nothing_pushed();

    Ok(())
}

#[laravel::test]
async fn the_batch_needs_a_text_and_an_offered_model(app: Application) -> laravel::Result<()> {
    let fixture = decided_review().await?;

    fixture
        .send(&app, &[("body", " "), ("model", "gpt-4")])
        .await
        .assert_invalid(&["body", "model"]);

    Ok(())
}

#[laravel::test]
async fn the_agent_only_works_where_the_reviewed_branch_is_checked_out(app: Application) -> laravel::Result<()> {
    let fixture = decided_review().await?;
    let queue = queue::fake();
    fixture.git.git(&["switch", "main"]).await;

    app.get(fixture.url())
        .await
        .assert_inertia()
        .equals("destination.folder", Value::Null)
        .equals("destination.current_branch", "main");
    fixture
        .send(&app, &[("body", "Corrija o total.")])
        .await
        .assert_invalid(&["batch"]);
    queue.assert_nothing_pushed();

    // A worktree on the branch will do...
    let worktree = fixture.git.root().with_file_name("worktree");
    let folder = worktree.display().to_string();
    fixture.git.git(&["worktree", "add", &folder, "feature"]).await;

    app.get(fixture.url())
        .await
        .assert_inertia()
        .equals("destination.folder", folder.as_str());
    fixture.send(&app, &[("body", "Corrija o total.")]).await;

    let delivery = Delivery::query().first_or_fail().await?;
    let processes = process::fake().with("*claude *", applied(&worktree));
    app.job(Deliver { delivery }).await.assert_succeeded();

    processes.assert_ran_where(|process| option(process, "--resume").is_some() && process.path() == worktree);

    Ok(())
}

#[laravel::test]
async fn a_batch_whose_branch_was_switched_meanwhile_never_reaches_the_agent(app: Application) -> laravel::Result<()> {
    let mut fixture = decided_review().await?;
    let delivery = fixture.sent(DeliveryStatus::Sending).await?;
    fixture.git.git(&["switch", "main"]).await;
    let processes = process::fake();

    app.job(Deliver {
        delivery: delivery.clone(),
    })
    .await
    .assert_succeeded();

    let delivery = Delivery::find_or_fail(delivery.id).await?;

    assert_eq!(delivery.status, DeliveryStatus::Failed);
    processes.assert_not_ran("*claude *");

    Ok(())
}

#[laravel::test]
async fn without_a_session_the_reviewer_takes_the_batch_to_the_agent(app: Application) -> laravel::Result<()> {
    let mut fixture = decided_review().await?;
    let queue = queue::fake();
    let review = &mut fixture.review;
    update!(review {
        agent_session_id: None::<String>
    })
    .await?;

    fixture
        .send(&app, &[("body", "Corrija o total.")])
        .await
        .assert_invalid(&["batch"]);
    fixture
        .send(&app, &[("body", "Corrija o total."), ("by_hand", "true")])
        .await
        .assert_redirect_to(fixture.end_url());

    let delivery = Delivery::query().first_or_fail().await?;

    assert_eq!(delivery.status, DeliveryStatus::ByHand);
    assert_eq!(delivery.body, "Corrija o total.");
    assert_eq!(fixture.round_status().await?, RoundStatus::BatchSent);
    assert_eq!(request_statuses().await?, [RequestStatus::Sent, RequestStatus::Sent]);
    queue.assert_nothing_pushed();

    Ok(())
}

#[laravel::test]
async fn what_the_agent_leaves_uncommitted_shows_and_it_can_be_asked_to_commit(
    app: Application,
) -> laravel::Result<()> {
    let fixture = decided_review().await?;
    let root = fixture.git.root().to_owned();

    {
        let _processes = process::fake().with("*claude *", {
            let root = root.clone();

            move |_: &Invocation| {
                std::fs::write(root.join("src/cart.rs"), "pub fn total() {}\n").expect("the file");

                process::result().output(applied(&root))
            }
        });

        fixture
            .send(&app, &[("body", "Corrija o total."), ("model", "opus")])
            .await;
    }

    app.get(fixture.url())
        .await
        .assert_inertia()
        .equals("deliveries.0.status", "done")
        .equals("destination.uncommitted_files", json!(["src/cart.rs"]));

    let queue = queue::fake();
    app.post(fixture.commit_url())
        .from(&fixture.url())
        .await
        .assert_redirect_to(fixture.end_url());

    let delivery = Delivery::query().order_by(Delivery::id.desc()).first_or_fail().await?;

    assert_eq!(
        (delivery.kind, delivery.model.as_deref()),
        (DeliveryKind::Commit, Some("opus"))
    );
    assert!(delivery.body.contains("`src/cart.rs`"));
    queue.assert_pushed_where::<Deliver>(|job| job.delivery.id == delivery.id);

    // One thing at a time, as the session can't take another until the agent ends...
    app.post(fixture.commit_url()).await.assert_status(409);

    let processes = process::fake().with("*claude *", applied(&root));
    app.job(Deliver { delivery }).await.assert_succeeded();

    processes.assert_ran_where(|process| {
        option(process, "--resume").as_deref() == Some(SESSION) && input(process).contains("Commite as que você fez")
    });

    Ok(())
}

#[laravel::test]
async fn there_is_nothing_to_commit_in_a_clean_folder(app: Application) -> laravel::Result<()> {
    let mut fixture = decided_review().await?;
    let url = fixture.commit_url();

    app.post(&url).await.assert_status(409);

    fixture.sent(DeliveryStatus::Done).await?;
    app.post(&url)
        .from(&fixture.url())
        .await
        .assert_redirect_back_with_errors(&["batch"]);

    assert_eq!(Delivery::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn a_batch_the_agent_never_got_can_be_sent_again(app: Application) -> laravel::Result<()> {
    let fixture = decided_review().await?;
    let missing = stream(&[json!({
        "type": "result", "subtype": "error_during_execution", "is_error": true, "session_id": SESSION,
        "errors": [format!("No conversation found with session ID: {SESSION}")],
    })]);
    let _processes = process::fake().with("git *", real_git).with(
        "*claude *",
        process::sequence([
            process::result().output(missing).exit_code(1),
            process::result().output(applied(fixture.git.root())),
        ]),
    );

    fixture.send(&app, &[("body", "Corrija o total.")]).await;

    let failed = Delivery::query().first_or_fail().await?;

    assert_eq!(failed.status, DeliveryStatus::Failed);
    assert!(failed.error.unwrap_or_default().contains("No conversation found"));
    assert_eq!(request_statuses().await?, [RequestStatus::Pending; 2]);

    app.get(fixture.url())
        .await
        .assert_inertia()
        .equals("body", "Corrija o total.");
    fixture.send(&app, &[("body", "Corrija só o total.")]).await;

    assert_eq!(request_statuses().await?, [RequestStatus::Sent; 2]);
    assert_eq!(Delivery::query().count().await?, 2);

    // Once the agent committed, what is left goes in the next round...
    fixture.git.commit_files("Fix the total", &[("src/cart.rs", "")]).await;
    fixture
        .send(&app, &[("body", "Corrija o total.")])
        .await
        .assert_status(409);

    Ok(())
}

#[laravel::test]
async fn a_round_that_asks_for_nothing_closes_and_completes_the_review(app: Application) -> laravel::Result<()> {
    let fixture = decided_review().await?;
    let url = format!("/reviews/{}/closure", fixture.review.id);

    app.post(&url)
        .from(&fixture.url())
        .await
        .assert_redirect_back_with_errors(&["batch"]);

    ChangeRequest::query().delete().await?;
    update!(Step::query() {
        decision: Decision::Approved
    })
    .await?;

    fixture
        .send(&app, &[("body", "Corrija o total.")])
        .await
        .assert_invalid(&["batch"]);
    app.post(&url).await.assert_redirect_to(fixture.end_url());

    assert_eq!(fixture.round_status().await?, RoundStatus::Closed);
    assert_eq!(
        Review::find_or_fail(fixture.review.id).await?.status,
        ReviewStatus::Completed
    );
    app.post(&url).await.assert_status(409);

    // Nor does it close with a doubt...
    update!(Review::query() {
        status: ReviewStatus::Open
    })
    .await?;
    update!(ReviewRound::query() {
        status: RoundStatus::InReview
    })
    .await?;
    update!(Step::query() {
        decision: Decision::Doubt
    })
    .await?;
    app.post(&url)
        .from(&fixture.url())
        .await
        .assert_redirect_back_with_errors(&["batch"]);

    Ok(())
}

#[laravel::test]
async fn a_review_is_not_deleted_while_the_agent_applies_its_batch(app: Application) -> laravel::Result<()> {
    let mut fixture = decided_review().await?;
    let mut delivery = fixture.sent(DeliveryStatus::Sending).await?;
    let url = format!("/reviews/{}", fixture.review.id);

    app.delete(&url)
        .from("/")
        .await
        .assert_redirect_back_with_errors(&["review"]);

    update!(delivery {
        status: DeliveryStatus::Done
    })
    .await?;
    app.delete(&url)
        .await
        .assert_redirect_to_route(repositories::show, fixture.review.repository_id);

    assert_eq!(Delivery::query().count().await?, 0);

    Ok(())
}
