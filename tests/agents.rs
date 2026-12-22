use std::io;
use std::time::Duration;

use app::agents::{self, Agent, AgentEvent, AgentFailed, ClaudeCode, Outcome, Permissions, Slots, Task};
use app::models::{AgentRun, Review, RunPurpose, RunStatus};
use laravel::process::{self, Invocation};
use laravel::testing::prelude::*;
use serde_json::Value;

const SESSION: &str = "2a7db8c1-d011-4774-aefa-c11298e35f04";

fn claude() -> ClaudeCode {
    ClaudeCode::new("claude")
}

/// An absolute path, which on Windows needs a drive.
const PROJECT: &str = if cfg!(windows) {
    r"C:\Users\reviewer\project"
} else {
    "/home/reviewer/project"
};

fn task(permissions: Permissions) -> Task {
    Task::new("Explique o passo.", PROJECT, permissions)
}

/// The lines Claude Code prints with `--output-format stream-json`, as the real program writes them.
fn stream(lines: &[Value]) -> String {
    lines.iter().map(|line| format!("{line}\n")).collect()
}

fn init() -> Value {
    json!({ "type": "system", "subtype": "init", "session_id": SESSION, "tools": ["Read", "Grep", "Glob"] })
}

fn text_delta(text: &str) -> Value {
    json!({
        "type": "stream_event",
        "event": { "type": "content_block_delta", "index": 0, "delta": { "type": "text_delta", "text": text } },
        "session_id": SESSION,
    })
}

fn success(result: &str) -> Value {
    json!({ "type": "result", "subtype": "success", "is_error": false, "result": result, "session_id": SESSION })
}

fn arguments(process: &Invocation) -> Vec<String> {
    process
        .arguments()
        .iter()
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect()
}

/// The value after `flag` in a command line.
fn option<'a>(command: &'a [String], flag: &str) -> Option<&'a str> {
    let position = command.iter().position(|argument| argument == flag)?;

    command.get(position + 1).map(String::as_str)
}

fn tools(list: Option<&str>) -> Vec<&str> {
    list.map(|list| list.split(',').collect()).unwrap_or_default()
}

async fn run_task(task: Task) -> (laravel::Result<Outcome>, Vec<AgentEvent>) {
    let mut events = Vec::new();
    let result = agents::run(&claude(), RunPurpose::Explain, None, task, |event| {
        events.push(event.clone())
    })
    .await;

    (result, events)
}

async fn last_run() -> AgentRun {
    AgentRun::query()
        .order_by(AgentRun::id.desc())
        .first()
        .await
        .unwrap()
        .expect("a recorded run")
}

#[test]
fn every_task_runs_headless_with_a_streamed_output() {
    let command = claude().command(&task(Permissions::ReadOnly));

    assert_eq!(&command[..2], ["claude", "-p"]);
    assert_eq!(option(&command, "--output-format"), Some("stream-json"));
    assert!(command.contains(&"--include-partial-messages".to_owned()));
    assert!(
        !command.contains(&"Explique o passo.".to_owned()),
        "the prompt goes through standard input"
    );
}

#[test]
fn the_read_only_profile_only_reads_and_searches() {
    let command = claude().command(&task(Permissions::ReadOnly));

    assert_eq!(option(&command, "--permission-mode"), Some("dontAsk"));
    assert_eq!(tools(option(&command, "--tools")), ["Read", "Grep", "Glob"]);
    assert_eq!(option(&command, "--allowedTools"), None);
    assert_eq!(
        tools(option(&command, "--disallowedTools")),
        ["Bash", "Edit", "Write", "NotebookEdit"]
    );
}

#[test]
fn the_read_and_commands_profile_also_runs_commands() {
    let command = claude().command(&task(Permissions::ReadAndCommands));

    assert_eq!(option(&command, "--permission-mode"), Some("dontAsk"));
    assert_eq!(tools(option(&command, "--tools")), ["Read", "Grep", "Glob", "Bash"]);
    assert_eq!(option(&command, "--allowedTools"), Some("Bash"));
}

#[test]
fn no_review_profile_can_edit_files() {
    for permissions in [Permissions::ReadOnly, Permissions::ReadAndCommands] {
        let command = claude().command(&task(permissions));
        let offered = [
            tools(option(&command, "--tools")),
            tools(option(&command, "--allowedTools")),
        ]
        .concat();
        let denied = tools(option(&command, "--disallowedTools"));

        for tool in ["Edit", "Write", "NotebookEdit"] {
            assert!(!offered.contains(&tool), "{permissions:?} offers {tool}");
            assert!(denied.contains(&tool), "{permissions:?} does not deny {tool}");
        }

        assert_ne!(option(&command, "--permission-mode"), Some("acceptEdits"));
        assert_ne!(option(&command, "--permission-mode"), Some("bypassPermissions"));
    }
}

#[test]
fn the_edit_profile_accepts_edits() {
    let command = claude().command(&task(Permissions::Edit));

    assert_eq!(option(&command, "--permission-mode"), Some("acceptEdits"));
    assert_eq!(option(&command, "--tools"), Some("default"));
    assert_eq!(option(&command, "--disallowedTools"), None);
}

#[test]
fn a_task_runs_the_model_it_picks_or_the_agents_default() {
    let picked = claude().command(&task(Permissions::ReadAndCommands).model("opus"));
    let default = claude().command(&task(Permissions::ReadAndCommands));

    assert_eq!(option(&picked, "--model"), Some("opus"));
    assert_eq!(option(&default, "--model"), None);
    assert!(claude().models().iter().any(|model| model.id == "opus"));
}

#[test]
fn a_task_can_resume_a_session_and_ask_for_structured_output() {
    let schema = json!({ "type": "object", "properties": { "summary": { "type": "string" } } });
    let command = claude().command(&task(Permissions::Edit).resume(SESSION).output_schema(schema.clone()));

    assert_eq!(option(&command, "--resume"), Some(SESSION));
    assert_eq!(
        serde_json::from_str::<Value>(option(&command, "--json-schema").unwrap()).unwrap(),
        schema
    );
}

#[test]
fn a_new_task_does_not_resume_anything() {
    let command = claude().command(&task(Permissions::ReadOnly));

    assert_eq!(option(&command, "--resume"), None);
    assert_eq!(option(&command, "--json-schema"), None);
}

#[test]
fn the_version_is_read_from_claude_codes_banner() {
    assert_eq!(
        claude().parse_version("2.1.353 (Claude Code)\n").as_deref(),
        Some("2.1.353")
    );
    assert_eq!(claude().parse_version("command not found"), None);
    assert!(agents::is_at_least("2.1.353", claude().minimum_version()));
    assert!(agents::is_at_least("2.2.0", "2.1.337"));
    assert!(!agents::is_at_least("2.1.99", "2.1.337"));
}

#[laravel::test]
async fn a_run_passes_the_prompt_through_standard_input_in_the_task_folder(_app: Application) {
    let processes = process::fake().with("claude *", stream(&[init(), success("Pronto.")]));

    let (result, _) = run_task(task(Permissions::ReadAndCommands)).await;
    result.unwrap();

    processes.assert_ran_where(|process| {
        process.program() == "claude"
            && process.path() == std::path::Path::new(PROJECT)
            && process.input() == Some(b"Explique o passo.".as_slice())
            && option(&arguments(process), "--allowedTools") == Some("Bash")
    });
}

#[laravel::test]
async fn the_answer_streams_as_partial_text_and_ends_with_the_whole_result(_app: Application) {
    let _processes = process::fake().with(
        "claude *",
        stream(&[
            init(),
            json!({ "type": "stream_event", "event": { "type": "message_start" }, "session_id": SESSION }),
            text_delta("A função "),
            text_delta("valida o e-mail."),
            json!({
                "type": "assistant",
                "message": { "content": [{ "type": "text", "text": "A função valida o e-mail." }] },
                "session_id": SESSION,
            }),
            success("A função valida o e-mail."),
        ]),
    );

    let (result, events) = run_task(task(Permissions::ReadOnly)).await;
    let outcome = result.unwrap();

    let texts: Vec<&str> = events
        .iter()
        .filter_map(|event| match event {
            AgentEvent::Text { text } => Some(text.as_str()),
            _ => None,
        })
        .collect();

    assert_eq!(texts, ["A função ", "valida o e-mail."]);
    assert_eq!(
        events.first(),
        Some(&AgentEvent::Started {
            session_id: SESSION.to_owned()
        })
    );
    assert!(matches!(events.last(), Some(AgentEvent::Finished(_))));
    assert_eq!(outcome.text, "A função valida o e-mail.");
    assert_eq!(outcome.session_id.as_deref(), Some(SESSION));
}

#[laravel::test]
async fn tool_calls_and_their_results_are_reported(_app: Application) {
    let _processes = process::fake().with(
        "claude *",
        stream(&[
            init(),
            json!({
                "type": "assistant",
                "message": { "content": [{
                    "type": "tool_use", "id": "toolu_1", "name": "Bash",
                    "input": { "command": "cargo test", "description": "Run the tests" },
                }] },
            }),
            json!({
                "type": "user",
                "message": { "content": [{
                    "type": "tool_result", "tool_use_id": "toolu_1", "content": "test result: ok", "is_error": false,
                }] },
            }),
            success("Os testes passam."),
        ]),
    );

    let (result, events) = run_task(task(Permissions::ReadAndCommands)).await;
    result.unwrap();

    assert!(events.contains(&AgentEvent::ToolCall {
        id: "toolu_1".to_owned(),
        name: "Bash".to_owned(),
        input: json!({ "command": "cargo test", "description": "Run the tests" }),
    }));
    assert!(events.contains(&AgentEvent::ToolResult {
        id: "toolu_1".to_owned(),
        output: "test result: ok".to_owned(),
        is_error: false,
    }));
}

#[laravel::test]
async fn structured_output_comes_back_as_json_without_its_plumbing(_app: Application) {
    let _processes = process::fake().with(
        "claude *",
        stream(&[
            init(),
            json!({
                "type": "assistant",
                "message": { "content": [{
                    "type": "tool_use", "id": "toolu_2", "name": "StructuredOutput", "input": { "summary": "Valida." },
                }] },
            }),
            json!({
                "type": "user",
                "message": { "content": [{
                    "type": "tool_result", "tool_use_id": "toolu_2", "content": "Structured output provided successfully",
                }] },
            }),
            json!({
                "type": "result", "subtype": "success", "is_error": false, "session_id": SESSION,
                "result": "{\"summary\":\"Valida.\"}", "structured_output": { "summary": "Valida." },
            }),
        ]),
    );

    let schema =
        json!({ "type": "object", "properties": { "summary": { "type": "string" } }, "required": ["summary"] });
    let (result, events) = run_task(task(Permissions::ReadOnly).output_schema(schema)).await;

    assert_eq!(result.unwrap().structured_output, Some(json!({ "summary": "Valida." })));
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, AgentEvent::ToolCall { .. } | AgentEvent::ToolResult { .. }))
    );
}

#[laravel::test]
async fn an_answer_missing_the_requested_structure_fails(_app: Application) {
    let _processes = process::fake().with("claude *", stream(&[init(), success("Sem JSON.")]));

    let schema = json!({ "type": "object" });
    let (result, _) = run_task(task(Permissions::ReadOnly).output_schema(schema)).await;

    assert!(result.unwrap_err().is::<AgentFailed>());
    assert_eq!(last_run().await.status, RunStatus::Failed);
}

#[laravel::test]
async fn a_run_is_recorded_with_its_command_session_and_log(_app: Application) {
    let review = Review::factory().create().await.unwrap();
    let _processes = process::fake().with("claude *", stream(&[init(), text_delta("Pronto."), success("Pronto.")]));

    let outcome = agents::run(
        &claude(),
        RunPurpose::Chat,
        Some(review.id),
        task(Permissions::ReadOnly),
        |_| {},
    )
    .await
    .unwrap();

    let run = AgentRun::find_or_fail(outcome.run.id).await.unwrap();

    assert_eq!(run.review_id, Some(review.id));
    assert_eq!(run.purpose, RunPurpose::Chat);
    assert_eq!(run.status, RunStatus::Succeeded);
    assert_eq!(run.session_id.as_deref(), Some(SESSION));
    assert!(run.command.starts_with("claude -p --output-format stream-json"));
    assert!(run.started_at.is_some() && run.finished_at.is_some());
    assert!(run.error.is_none());
    assert!(run.log.contains("\"subtype\":\"init\""));
    assert!(run.log.contains("\"type\":\"result\""));
    assert!(
        !run.log.contains("stream_event"),
        "the partial text is left out of the log"
    );
}

#[laravel::test]
async fn an_error_result_fails_the_run_with_the_agents_message(_app: Application) {
    let message = format!("No conversation found with session ID: {SESSION}");
    let _processes = process::fake().with(
        "claude *",
        process::result()
            .output(stream(&[json!({
                "type": "result", "subtype": "error_during_execution", "is_error": true,
                "result": null, "errors": [message],
            })]))
            .exit_code(1),
    );

    let (result, events) = run_task(task(Permissions::Edit).resume(SESSION)).await;
    let error = result.unwrap_err();
    let failed = error.downcast_ref::<AgentFailed>().expect("the agent's failure");

    assert_eq!(failed.message, message);
    assert!(
        matches!(events.last(), Some(AgentEvent::Finished(finish)) if finish.error.as_deref() == Some(message.as_str()))
    );

    let run = AgentRun::find_or_fail(failed.run_id).await.unwrap();
    assert_eq!(run.status, RunStatus::Failed);
    assert_eq!(run.error.as_deref(), Some(message.as_str()));
}

#[laravel::test]
async fn a_stream_cut_short_keeps_what_arrived_and_fails(_app: Application) {
    let _processes = process::fake().with(
        "claude *",
        process::result()
            .output(stream(&[init(), text_delta("A função ")]))
            .error_output("API Error: Connection closed\n")
            .exit_code(1),
    );

    let (result, events) = run_task(task(Permissions::ReadOnly)).await;
    let error = result.unwrap_err();

    assert_eq!(
        error.downcast_ref::<AgentFailed>().unwrap().message,
        "API Error: Connection closed"
    );
    assert!(events.contains(&AgentEvent::Text {
        text: "A função ".to_owned()
    }));

    let run = last_run().await;
    assert_eq!(run.status, RunStatus::Failed);
    assert_eq!(
        run.session_id.as_deref(),
        Some(SESSION),
        "the session is known from the start"
    );
}

#[laravel::test]
async fn lines_that_are_not_json_are_ignored(_app: Application) {
    let output = format!("Warning: something odd\n{}", stream(&[init(), success("Pronto.")]));
    let _processes = process::fake().with("claude *", output);

    let (result, _) = run_task(task(Permissions::ReadOnly)).await;

    assert_eq!(result.unwrap().text, "Pronto.");
}

#[laravel::test]
async fn a_missing_program_fails_the_run_with_a_clear_message(_app: Application) {
    let _processes = process::fake().with("claude *", process::result().failed_to_start(io::ErrorKind::NotFound));

    let (result, _) = run_task(task(Permissions::ReadOnly)).await;

    assert!(result.unwrap_err().to_string().contains("não foi encontrado"));
    assert_eq!(last_run().await.status, RunStatus::Failed);
}

#[laravel::test]
async fn a_run_that_takes_too_long_is_stopped(_app: Application) {
    let _processes = process::fake().with("claude *", process::result().output(stream(&[init()])).timed_out());

    let (result, _) = run_task(task(Permissions::ReadOnly)).await;

    assert!(result.unwrap_err().to_string().contains("tempo limite"));
    assert_eq!(last_run().await.status, RunStatus::Failed);
}

#[laravel::test]
async fn places_under_the_limit_run_out_and_come_back(_app: Application) {
    let slots = Slots::new(2);

    let first = slots.try_acquire().await.unwrap().expect("a free place");
    let second = slots.try_acquire().await.unwrap().expect("another free place");
    assert!(slots.try_acquire().await.unwrap().is_none());

    first.release().await.unwrap();
    let third = slots.try_acquire().await.unwrap();
    assert!(third.is_some());

    second.release().await.unwrap();
    third.unwrap().release().await.unwrap();
}

#[laravel::test]
async fn work_in_the_background_leaves_a_place_for_the_reviewer(_app: Application) {
    let slots = Slots::new(2);

    let background = slots.in_background().try_acquire().await.unwrap();
    assert!(background.is_some());
    assert!(slots.in_background().try_acquire().await.unwrap().is_none());

    let asked = slots.try_acquire().await.unwrap();
    assert!(asked.is_some());

    // With a single place there is none to keep, so both take turns...
    assert!(Slots::new(1).in_background().try_acquire().await.unwrap().is_none());
    background.unwrap().release().await.unwrap();
    assert!(Slots::new(1).in_background().try_acquire().await.unwrap().is_some());
}

#[laravel::test]
async fn a_run_waits_in_the_queue_while_the_limit_is_reached(_app: Application) {
    let _processes = process::fake().with("claude *", stream(&[init(), success("Pronto.")]));
    let slots = Slots::configured();
    let held = [
        slots.try_acquire().await.unwrap().unwrap(),
        slots.try_acquire().await.unwrap().unwrap(),
    ];

    let waiting = tokio::time::timeout(Duration::from_millis(1500), run_task(task(Permissions::ReadOnly))).await;
    assert!(waiting.is_err(), "the run started past the limit of 2");
    assert_eq!(last_run().await.status, RunStatus::Queued);

    let [first, second] = held;
    first.release().await.unwrap();

    let (result, _) = run_task(task(Permissions::ReadOnly)).await;
    assert_eq!(result.unwrap().run.status, RunStatus::Succeeded);

    second.release().await.unwrap();
}
