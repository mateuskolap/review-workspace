mod support;

use app::agents::ActivityKind;
use app::chat;
use app::jobs::AnswerMessage;
use app::models::{
    ChangeType, Conversation, Explanation, Message, MessageRole, MessageStatus, Repository, Review, ReviewRound,
    RoundPart, RoundStatus, Source, SourceType, Step, StepKind, SymbolKind, ToolStatus, ToolUse,
};
use laravel::model::{create, update};
use laravel::process::{self, Invocation};
use laravel::queue;
use laravel::testing::prelude::*;
use serde_json::Value;
use support::GitRepository;

const SESSION: &str = "5b1f0c7e-4d2a-4a8e-9f3b-0c1d2e3f4a5b";
const NEW_SESSION: &str = "9c2d1e8f-1a2b-4c3d-8e4f-5a6b7c8d9e0f";

struct Fixture {
    git: GitRepository,
    review: Review,
    round: ReviewRound,
    step: Step,
}

/// An open review of a branch that makes `one` return 2.
async fn open_review() -> laravel::Result<Fixture> {
    let git = GitRepository::new().await;

    git.commit_files("Add one", &[("src/lib.rs", "pub fn one() -> u8 {\n    1\n}\n")])
        .await;
    let base = git.rev_parse("HEAD").await;
    git.git(&["switch", "--create", "feature"]).await;
    git.commit_files("Change one", &[("src/lib.rs", "pub fn one() -> u8 {\n    2\n}\n")])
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
    let step = create!(Step {
        round: &round,
        position: 1u32,
        kind: StepKind::Symbol,
        language: "rust",
        file_path: "src/lib.rs",
        symbol_name: "one",
        symbol_kind: SymbolKind::Function,
        change_type: ChangeType::Modified,
        diff: "@@ -1,3 +1,3 @@\n pub fn one() -> u8 {\n-    1\n+    2\n }\n",
        lines_changed: 2u32,
    })
    .await?;

    Ok(Fixture {
        git,
        review,
        round,
        step,
    })
}

impl Fixture {
    fn step_url(&self) -> String {
        format!("/reviews/{}/steps/{}", self.review.id, self.step.id)
    }

    /// Asks about the step, answering right away: queued jobs run at once in tests.
    async fn ask_step(&self, app: &Application, question: &str) {
        app.post(format!("{}/messages", self.step_url()))
            .from(&self.step_url())
            .form([("content", question), ("model", "haiku")])
            .await
            .assert_redirect_to(self.step_url());
    }

    async fn ask_review(&self, app: &Application, question: &str) {
        app.post(format!("/reviews/{}/messages", self.review.id))
            .from(&self.step_url())
            .form([("content", question), ("model", "sonnet")])
            .await
            .assert_redirect_to(self.step_url());
    }
}

fn stream(lines: &[Value]) -> String {
    lines.iter().map(|line| format!("{line}\n")).collect()
}

fn init(session: &str) -> Value {
    json!({ "type": "system", "subtype": "init", "session_id": session })
}

fn text(text: &str) -> Value {
    json!({
        "type": "stream_event",
        "event": { "type": "content_block_delta", "index": 0, "delta": { "type": "text_delta", "text": text } },
    })
}

fn tool_call(id: &str, name: &str, input: Value) -> Value {
    json!({
        "type": "assistant",
        "message": { "content": [{ "type": "tool_use", "id": id, "name": name, "input": input }] },
    })
}

fn tool_result(id: &str, output: &str, is_error: bool) -> Value {
    json!({
        "type": "user",
        "message": { "content": [{
            "type": "tool_result", "tool_use_id": id, "content": output, "is_error": is_error,
        }] },
    })
}

fn success(session: &str, result: &str) -> Value {
    json!({ "type": "result", "subtype": "success", "is_error": false, "result": result, "session_id": session })
}

fn answer(session: &str, answer: &str) -> String {
    stream(&[init(session), text(answer), success(session, answer)])
}

/// What Claude Code prints when asked to resume a session it no longer has.
fn missing_session() -> String {
    stream(&[json!({
        "type": "result", "subtype": "error_during_execution", "is_error": true, "session_id": SESSION,
        "errors": [format!("No conversation found with session ID: {SESSION}")],
    })])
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

/// Whether the command line leaves the agent without the tools that edit files.
fn only_reads_and_runs_commands(process: &Invocation) -> bool {
    let tools = |flag| -> Vec<String> {
        option(process, flag)
            .unwrap_or_default()
            .split(',')
            .map(str::to_owned)
            .collect()
    };
    let denied = tools("--disallowedTools");

    option(process, "--permission-mode").as_deref() == Some("dontAsk")
        && tools("--tools") == ["Read", "Grep", "Glob", "Bash"]
        && tools("--allowedTools") == ["Bash"]
        && ["Edit", "Write", "NotebookEdit"]
            .iter()
            .all(|tool| denied.iter().any(|denied| denied == tool))
}

#[laravel::test]
async fn asking_adds_the_question_and_starts_the_answer(app: Application) -> laravel::Result<()> {
    let fixture = open_review().await?;
    let queue = queue::fake();

    fixture.ask_step(&app, " Por que 2? ").await;

    let conversation = Conversation::query().first_or_fail().await?;
    let messages = chat::messages(&fixture.review, Some(&fixture.step)).await?;

    assert_eq!(conversation.step_id, Some(fixture.step.id));
    assert_eq!(messages.len(), 2);
    assert_eq!(
        (messages[0].role, messages[0].content.as_str()),
        (MessageRole::User, "Por que 2?")
    );
    assert_eq!(
        (messages[1].role, messages[1].status, messages[1].model.as_deref()),
        (MessageRole::Assistant, MessageStatus::Generating, Some("haiku"))
    );
    queue.assert_pushed_where::<AnswerMessage>(|job| job.message.id == messages[1].id);

    Ok(())
}

#[laravel::test]
async fn the_answer_is_kept_with_the_commands_the_ai_ran(app: Application) -> laravel::Result<()> {
    let fixture = open_review().await?;
    let file = format!("{}/src/lib.rs", fixture.git.path());
    let _processes = process::fake().with(
        "*claude *",
        stream(&[
            init(SESSION),
            text("Vou rodar "),
            text("os testes."),
            tool_call("t1", "Bash", json!({ "command": "cargo test" })),
            tool_result("t1", "test result: ok. 3 passed\n", false),
            tool_call("t2", "Read", json!({ "file_path": file })),
            tool_result("t2", "pub fn one() -> u8 {", false),
            text("Passaram."),
            success(SESSION, "Passaram."),
        ]),
    );

    fixture.ask_step(&app, "Os testes passam?").await;

    let messages = chat::messages(&fixture.review, Some(&fixture.step)).await?;
    let answer = &messages[1];

    assert_eq!(answer.status, MessageStatus::Ready);
    assert_eq!(answer.content, "Vou rodar os testes.\n\nPassaram.");
    assert_eq!(
        *answer.events,
        [
            ToolUse {
                id: "t1".to_owned(),
                kind: ActivityKind::Command,
                detail: "cargo test".to_owned(),
                output: Some("test result: ok. 3 passed".to_owned()),
                status: ToolStatus::Done,
                position: 20,
            },
            ToolUse {
                id: "t2".to_owned(),
                kind: ActivityKind::Read,
                detail: "src/lib.rs".to_owned(),
                output: None,
                status: ToolStatus::Done,
                position: 20,
            },
        ]
    );

    app.get(fixture.step_url())
        .await
        .assert_inertia()
        .component("Steps/Show")
        .has_count("step_messages", 2)
        .equals("step_messages.0.content", "Os testes passam?")
        .equals("step_messages.1.events.0.detail", "cargo test")
        .has_count("review_messages", 0);

    Ok(())
}

#[laravel::test]
async fn the_first_question_carries_the_step_and_the_next_ones_resume_the_session(
    app: Application,
) -> laravel::Result<()> {
    let mut fixture = open_review().await?;
    let explanation = Explanation {
        model: None,
        summary: "Passa a devolver 2.".to_owned(),
        changes: Vec::new(),
        impacts: Vec::new(),
        conventions: None,
    };
    let step = &mut fixture.step;
    update!(step {
        explanation: Some(explanation)
    })
    .await?;

    let processes = process::fake().with(
        "*claude *",
        process::sequence([answer(SESSION, "Porque sim."), answer(SESSION, "Nada quebra.")]),
    );

    fixture.ask_step(&app, "Por que 2?").await;
    fixture.ask_step(&app, "E quem chama?").await;

    processes
        .assert_ran_where(|process| {
            let prompt = input(process);

            option(process, "--resume").is_none()
                && option(process, "--model").as_deref() == Some("haiku")
                && process.path() == fixture.git.root()
                && prompt.contains("- Símbolo: `one` (function)")
                && prompt.contains("[D1]\n-    1\n[I1]\n+    2\n")
                && prompt.contains("    2 |     2\n")
                && prompt.contains("Passa a devolver 2.")
                && prompt.contains("## A pergunta\n\nPor que 2?")
        })
        .assert_ran_where(|process| {
            let prompt = input(process);

            option(process, "--resume").as_deref() == Some(SESSION)
                && prompt.starts_with("E quem chama?")
                && !prompt.contains("## O passo")
        });
    assert_eq!(Conversation::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn a_conversation_goes_on_when_the_agent_lost_its_session(app: Application) -> laravel::Result<()> {
    let fixture = open_review().await?;
    let processes = process::fake().with(
        "*claude *",
        process::sequence([
            process::result().output(answer(SESSION, "Porque sim.")),
            process::result().output(missing_session()).exit_code(1),
            process::result().output(answer(NEW_SESSION, "Nada quebra.")),
        ]),
    );

    fixture.ask_step(&app, "Por que 2?").await;
    fixture.ask_step(&app, "E quem chama?").await;

    processes.assert_ran_where(|process| {
        let prompt = input(process);

        option(process, "--resume").is_none()
            && prompt.contains("Pessoa:\nPor que 2?\n\nVocê:\nPorque sim.\n")
            && prompt.contains("## A pergunta\n\nE quem chama?")
    });

    let messages = chat::messages(&fixture.review, Some(&fixture.step)).await?;
    let conversation = Conversation::query().first_or_fail().await?;

    assert_eq!(messages[3].status, MessageStatus::Ready);
    assert_eq!(messages[3].content, "Nada quebra.");
    assert_eq!(conversation.agent_session_id.as_deref(), Some(NEW_SESSION));

    Ok(())
}

#[laravel::test]
async fn the_review_chat_knows_the_whole_script_and_has_its_own_conversation(app: Application) -> laravel::Result<()> {
    let fixture = open_review().await?;
    create!(Step {
        round: &fixture.round,
        position: 2u32,
        kind: StepKind::Symbol,
        language: "rust",
        file_path: "src/cart.rs",
        symbol_name: "Cart::total",
        symbol_kind: SymbolKind::Method,
        change_type: ChangeType::Added,
        diff: "",
        lines_changed: 12u32,
    })
    .await?;
    let processes = process::fake().with(
        "*claude *",
        process::sequence([answer(SESSION, "Do passo."), answer(NEW_SESSION, "Da revisão.")]),
    );

    fixture.ask_step(&app, "E este passo?").await;
    fixture.ask_review(&app, "O que muda no geral?").await;

    let (base, head) = (
        fixture.round.base_ref.clone().unwrap_or_default(),
        fixture.round.head_ref.clone().unwrap_or_default(),
    );

    processes.assert_ran_where(|process| {
        let prompt = input(process);

        option(process, "--resume").is_none()
            && prompt.contains("a branch `feature` contra a `main`")
            && prompt.contains("1. `one` em src/lib.rs (alterado, linhas alteradas: 2)")
            && prompt.contains("2. `Cart::total` em src/cart.rs (criado, linhas alteradas: 12)")
            && prompt.contains(&format!("git diff {base} {head}"))
    });

    let of_review = chat::messages(&fixture.review, None).await?;
    let of_step = chat::messages(&fixture.review, Some(&fixture.step)).await?;

    assert_eq!(of_review[1].content, "Da revisão.");
    assert_eq!(of_step[1].content, "Do passo.");

    Ok(())
}

#[laravel::test]
async fn the_review_chat_learns_the_new_numbers_of_the_steps(app: Application) -> laravel::Result<()> {
    let mut fixture = open_review().await?;

    {
        let _processes = process::fake().with("*claude *", answer(SESSION, "O retorno."));
        fixture.ask_review(&app, "O que mudou?").await;
    }

    app.travel(1.minutes());
    let part = create!(RoundPart {
        round: &fixture.round,
        position: 1u32,
        title: "Retorno de one",
    })
    .await?;
    update!(fixture.step { part_id: part.id }).await?;
    update!(fixture.round {
        numbered_at: laravel::now()
    })
    .await?;
    app.travel(1.minutes());

    let processes = process::fake().with("*claude *", answer(SESSION, "Sim."));
    fixture.ask_review(&app, "E o passo 1?").await;
    fixture.ask_review(&app, "Só isso?").await;

    processes.assert_ran_where(|process| {
        let prompt = input(process);

        option(process, "--resume").as_deref() == Some(SESSION)
            && prompt.contains("A numeração dos passos mudou")
            && prompt.contains("### Parte 1: Retorno de one\n\n1. `one`")
            && prompt.contains("E o passo 1?")
    });
    processes.assert_ran_where(|process| input(process).starts_with("Só isso?"));

    Ok(())
}

#[laravel::test]
async fn an_edit_the_ai_tries_is_denied_and_shows_as_failed(app: Application) -> laravel::Result<()> {
    let fixture = open_review().await?;
    let denial = "Error: No such tool available: Edit. Edit is not enabled in this context.";
    let processes = process::fake().with(
        "*claude *",
        stream(&[
            init(SESSION),
            tool_call("t1", "Edit", json!({ "file_path": "src/lib.rs", "new_string": "3" })),
            tool_result("t1", denial, true),
            text("Não posso editar durante a revisão."),
            success(SESSION, "Não posso editar durante a revisão."),
        ]),
    );

    fixture.ask_step(&app, "Troque por 3.").await;
    fixture.ask_review(&app, "Troque por 3.").await;

    for purpose in ["## O passo", "## O roteiro"] {
        processes.assert_ran_where(|process| input(process).contains(purpose) && only_reads_and_runs_commands(process));
    }

    let messages = chat::messages(&fixture.review, Some(&fixture.step)).await?;
    let attempt = &messages[1].events[0];

    assert_eq!(
        (attempt.kind, attempt.detail.as_str()),
        (ActivityKind::Edit, "src/lib.rs")
    );
    assert_eq!(attempt.status, ToolStatus::Failed);
    assert_eq!(attempt.output.as_deref(), Some(denial));

    Ok(())
}

#[laravel::test]
async fn a_failed_answer_keeps_what_was_written_and_the_reason(app: Application) -> laravel::Result<()> {
    let fixture = open_review().await?;
    let _processes = process::fake().with(
        "*claude *",
        process::result()
            .output(stream(&[
                init(SESSION),
                text("Começando"),
                json!({
                    "type": "result", "subtype": "error_during_execution", "is_error": true, "session_id": SESSION,
                    "errors": ["Limite de uso atingido."],
                }),
            ]))
            .exit_code(1),
    );

    fixture.ask_step(&app, "Por que 2?").await;

    let messages = chat::messages(&fixture.review, Some(&fixture.step)).await?;

    assert_eq!(messages[1].status, MessageStatus::Failed);
    assert_eq!(messages[1].content, "Começando");
    assert_eq!(messages[1].error.as_deref(), Some("Limite de uso atingido."));
    assert!(!chat::is_answering(&fixture.review, Some(&fixture.step)).await?);

    Ok(())
}

#[laravel::test]
async fn a_question_needs_a_text_and_an_offered_model(app: Application) -> laravel::Result<()> {
    let fixture = open_review().await?;
    let queue = queue::fake();

    for url in [
        format!("{}/messages", fixture.step_url()),
        format!("/reviews/{}/messages", fixture.review.id),
    ] {
        app.post(url)
            .from(&fixture.step_url())
            .form([("content", ""), ("model", "gpt-4")])
            .await
            .assert_invalid_messages(&[
                ("content", "Escreva a sua pergunta."),
                ("model", "Escolha um modelo da lista."),
            ]);
    }

    assert_eq!(Message::query().count().await?, 0);
    queue.assert_nothing_pushed();

    Ok(())
}

#[laravel::test]
async fn questions_wait_for_the_answer_and_for_an_open_round(app: Application) -> laravel::Result<()> {
    let mut fixture = open_review().await?;
    let _queue = queue::fake();
    let step_url = format!("{}/messages", fixture.step_url());
    let review_url = format!("/reviews/{}/messages", fixture.review.id);
    let question = [("content", "E agora?"), ("model", "sonnet")];

    fixture.ask_step(&app, "Por que 2?").await;
    app.post(&step_url).form(question).await.assert_status(409);

    // The other conversation is free...
    fixture.ask_review(&app, "O que muda?").await;
    app.post(&review_url).form(question).await.assert_status(409);

    Message::query().delete().await?;
    let round = &mut fixture.round;
    update!(round {
        status: RoundStatus::Closed
    })
    .await?;

    app.post(&step_url).form(question).await.assert_status(409);
    app.post(&review_url).form(question).await.assert_status(409);

    Ok(())
}

#[laravel::test]
async fn a_step_of_another_review_has_no_chat_here(app: Application) -> laravel::Result<()> {
    let fixture = open_review().await?;
    let other = Review::factory().create().await?;

    app.post(format!("/reviews/{}/steps/{}/messages", other.id, fixture.step.id))
        .form([("content", "Por que 2?"), ("model", "sonnet")])
        .await
        .assert_not_found();

    Ok(())
}
