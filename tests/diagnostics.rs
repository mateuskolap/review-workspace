use std::io;

use app::http::handlers::diagnostics;
use app::models::{AgentRun, RunPurpose, RunStatus};
use laravel::process;
use laravel::testing::prelude::*;
use serde_json::Value;

#[laravel::test]
async fn the_page_shows_the_installed_version_of_claude_code(app: Application) {
    let processes = process::fake().with("*claude --version", "2.1.353 (Claude Code)\n");

    app.get("/diagnostics")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Diagnostics/Show")
        .equals("installation.agent", "Claude Code")
        .equals("installation.installed", true)
        .equals("installation.version", "2.1.353")
        .equals("installation.supported", true)
        .equals("max_concurrent_runs", 2)
        .equals("test_run", Value::Null);

    processes.assert_ran("/nonexistent/claude --version");
}

#[laravel::test]
async fn an_old_version_is_flagged_as_unsupported(app: Application) {
    let _processes = process::fake().with("*claude --version", "2.0.1 (Claude Code)\n");

    app.get("/diagnostics")
        .await
        .assert_inertia()
        .equals("installation.version", "2.0.1")
        .equals("installation.supported", false);
}

#[laravel::test]
async fn a_missing_program_is_reported_as_not_installed(app: Application) {
    let _processes = process::fake().with(
        "*claude --version",
        process::result().failed_to_start(io::ErrorKind::NotFound),
    );

    app.get("/diagnostics")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("installation.installed", false)
        .equals("installation.version", Value::Null)
        .equals("installation.supported", false);
}

#[laravel::test]
async fn the_test_run_asks_for_a_structured_answer_with_read_only_permissions(app: Application) {
    let output = [
        json!({ "type": "system", "subtype": "init", "session_id": "test-session" }),
        json!({
            "type": "result", "subtype": "success", "is_error": false, "session_id": "test-session",
            "result": "{\"ok\":true}", "structured_output": { "ok": true },
        }),
    ]
    .map(|line| format!("{line}\n"))
    .concat();
    let processes = process::fake().with("*claude -p *", output);

    app.post("/diagnostics/test-run")
        .await
        .assert_redirect_to_route(diagnostics::show, ());

    let run = AgentRun::query().first().await.unwrap().expect("the test run");
    assert_eq!(run.purpose, RunPurpose::Diagnostic);
    assert_eq!(run.status, RunStatus::Succeeded);
    assert_eq!(run.session_id.as_deref(), Some("test-session"));
    assert_eq!(run.review_id, None);

    processes.assert_ran_where(|process| {
        let arguments: Vec<_> = process
            .arguments()
            .iter()
            .map(|argument| argument.to_string_lossy())
            .collect();

        process.path() == std::env::temp_dir()
            && arguments
                .windows(2)
                .any(|pair| pair[0] == "--tools" && pair[1] == "Read,Grep,Glob")
            && arguments.iter().any(|argument| argument == "--json-schema")
    });
}

#[laravel::test]
async fn a_failed_test_run_shows_why_on_the_page(app: Application) {
    let _processes = process::fake()
        .with(
            "*claude -p *",
            process::result().failed_to_start(io::ErrorKind::NotFound),
        )
        .with(
            "*claude --version",
            process::result().failed_to_start(io::ErrorKind::NotFound),
        );

    app.post("/diagnostics/test-run")
        .await
        .assert_redirect_to_route(diagnostics::show, ());

    app.get("/diagnostics")
        .await
        .assert_inertia()
        .equals("test_run.status", "failed")
        .satisfies("test_run.error", |error: String| error.contains("não foi encontrado"))
        .missing("test_run.log");
}
