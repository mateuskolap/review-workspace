mod support;

use std::fs;
use std::path::{Path, PathBuf};

use app::http::handlers::reviews;
use app::models::{AdherenceStatus, AgentRun, Repository, Review, ReviewedAgent, RunPurpose};
use laravel::model::create;
use laravel::queue;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;
use support::GitRepository;

/// One folder for every test, as Claude Code keeps the sessions of each repository in a folder of its own.
const CONFIG_DIR: &str = concat!(env!("CARGO_TARGET_TMPDIR"), "/claude");

fn with_sessions() -> Application {
    app::testing::configure()
        .with_env("CLAUDE_CONFIG_DIR", CONFIG_DIR)
        .create()
}

/// The sessions Claude Code would keep for a folder, removed when dropped.
struct Sessions {
    cwd: PathBuf,
    project: PathBuf,
}

impl Sessions {
    fn of(cwd: &Path) -> Self {
        let name: String = cwd
            .to_string_lossy()
            .chars()
            .map(|char| if char.is_ascii_alphanumeric() { char } else { '-' })
            .collect();
        let project = Path::new(CONFIG_DIR).join("projects").join(name);
        fs::create_dir_all(&project).expect("the project's folder");

        Self {
            cwd: cwd.to_owned(),
            project,
        }
    }

    fn write(&self, id: &str, lines: &[Value]) {
        let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
        self.write_raw(id, &text);
    }

    fn write_raw(&self, id: &str, text: &str) {
        fs::write(self.project.join(format!("{id}.jsonl")), text).expect("the session");
    }

    /// What Claude Code records for a message, `minutes` from now.
    fn record(&self, kind: &str, minutes: i64, branch: &str, content: Value) -> Value {
        json!({
            "parentUuid": null, "isSidechain": false, "type": kind, "timestamp": at(minutes),
            "message": { "role": kind, "content": content },
            "cwd": self.cwd, "gitBranch": branch, "version": "2.1.353",
        })
    }

    fn prompt(&self, minutes: i64, branch: &str, text: &str) -> Value {
        with(
            self.record("user", minutes, branch, json!(text)),
            json!({ "origin": { "kind": "human" } }),
        )
    }

    fn tool(&self, minutes: i64, branch: &str, name: &str, input: Value) -> Value {
        let call = json!([{ "type": "tool_use", "id": "t1", "name": name, "input": input }]);

        self.record("assistant", minutes, branch, call)
    }

    fn write_file(&self, minutes: i64, branch: &str, path: &str) -> Value {
        self.tool(
            minutes,
            branch,
            "Write",
            json!({ "file_path": self.cwd.join(path), "content": "" }),
        )
    }
}

impl Drop for Sessions {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.project);
    }
}

fn at(minutes: i64) -> String {
    let now = Timestamp::now().as_second();

    // Half a minute off, so the seconds a test takes never change the minutes it counts...
    Timestamp::from_second(now + minutes * 60 - 30)
        .expect("a time")
        .to_string()
}

fn with(mut record: Value, fields: Value) -> Value {
    record
        .as_object_mut()
        .expect("a record")
        .extend(fields.as_object().expect("fields").clone());

    record
}

/// A repository whose `feature` branch adds two files, with the last commit made now.
async fn repository_with_feature() -> (GitRepository, Repository) {
    let git = GitRepository::new().await;
    git.git(&["switch", "--create", "feature"]).await;
    git.commit_files(
        "Add a cart",
        &[
            ("src/cart.rs", "pub struct Cart;\n"),
            ("src/total.rs", "pub fn total() {}\n"),
        ],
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

async fn candidates(app: &Application, repository: &Repository) -> Value {
    let response = app
        .get(format!(
            "/review-form/sessions?repository={}&base=main&head=feature",
            repository.id
        ))
        .await;

    response.assert_ok();
    serde_json::from_str(&response.text()).expect("JSON")
}

fn ids(candidates: &Value) -> Vec<&str> {
    candidates["sessions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|session| session["id"].as_str())
        .collect()
}

async fn open_review(app: &Application, repository: &Repository, session_id: &str) -> laravel::testing::TestResponse {
    app.post("/reviews")
        .from("/reviews")
        .form([
            ("repository_id", repository.id.to_string().as_str()),
            ("base", "main"),
            ("head", "feature"),
            ("session_id", session_id),
        ])
        .await
}

#[laravel::test(app = with_sessions)]
async fn the_session_that_made_the_branch_is_suggested_with_the_reason(app: Application) {
    let (git, repository) = repository_with_feature().await;
    let sessions = Sessions::of(git.root());
    sessions.write(
        "made-it",
        &[
            sessions.prompt(-30, "main", "Crie um carrinho"),
            sessions.write_file(-20, "feature", "src/cart.rs"),
            json!({ "type": "ai-title", "aiTitle": "Carrinho de compras" }),
            sessions.record("assistant", 10, "feature", json!([])),
        ],
    );
    sessions.write(
        "passed-by",
        &[
            sessions.prompt(20, "feature", "O que é um carrinho?"),
            sessions.record("assistant", 21, "feature", json!([])),
        ],
    );
    sessions.write(
        "elsewhere",
        &[
            sessions.prompt(-3000, "main", "Arrume o README"),
            sessions.write_file(-2990, "main", "README.md"),
        ],
    );

    let found = candidates(&app, &repository).await;

    assert_eq!(found["suggested"], "made-it");
    assert_eq!(ids(&found), ["made-it", "passed-by", "elsewhere"]);
    assert_eq!(found["sessions"][0]["title"], "Carrinho de compras");
    assert_eq!(
        found["sessions"][0]["reason"],
        "mesma branch, editou 1 de 2 arquivos do diff, último commit feito durante a sessão"
    );
    assert_eq!(found["sessions"][1]["title"], "O que é um carrinho?");
    assert_eq!(found["sessions"][2]["reason"], "mesmo repositório");
}

#[laravel::test(app = with_sessions)]
async fn a_session_that_only_passed_by_the_branch_is_offered_but_not_suggested(app: Application) {
    let (git, repository) = repository_with_feature().await;
    let sessions = Sessions::of(git.root());
    sessions.write("passed-by", &[sessions.prompt(90, "feature", "O que é um carrinho?")]);

    let found = candidates(&app, &repository).await;

    assert_eq!(found["suggested"], Value::Null);
    assert_eq!(ids(&found), ["passed-by"]);
}

#[laravel::test(app = with_sessions)]
async fn files_written_through_the_shell_count_as_edited(app: Application) {
    let (git, repository) = repository_with_feature().await;
    let sessions = Sessions::of(git.root());
    sessions.write(
        "shell",
        &[
            sessions.prompt(-30, "feature", "Crie um carrinho"),
            sessions.tool(
                -20,
                "feature",
                "Bash",
                json!({ "command": "cat > src/cart.rs <<'EOF'\npub struct Cart;\nEOF" }),
            ),
            sessions.tool(
                -19,
                "feature",
                "Bash",
                json!({ "command": "cd src && sed -i 's/a/b/' total.rs" }),
            ),
        ],
    );
    sessions.write(
        "reader",
        &[
            sessions.prompt(-30, "feature", "Leia o carrinho"),
            sessions.tool(
                -20,
                "feature",
                "Bash",
                json!({ "command": "cat src/cart.rs src/total.rs 2>/dev/null" }),
            ),
        ],
    );

    let found = candidates(&app, &repository).await;

    assert_eq!(
        found["sessions"][0]["reason"],
        "mesma branch, editou 2 de 2 arquivos do diff, terminou 19 min antes do último commit"
    );
    assert_eq!(
        found["sessions"][1]["reason"],
        "mesma branch, terminou 20 min antes do último commit"
    );
}

#[laravel::test(app = with_sessions)]
async fn sessions_of_other_folders_are_left_out_but_worktrees_count(app: Application) {
    let (git, repository) = repository_with_feature().await;

    // Both `project-old` and `project/old` become `...-project-old` in the name of the sessions' folder...
    let sibling = Sessions::of(&git.root().with_file_name("project-old"));
    sibling.write("sibling", &[sibling.prompt(-5, "feature", "Crie um carrinho")]);

    let subfolder = Sessions::of(&git.root().join("src"));
    subfolder.write("subfolder", &[subfolder.prompt(-5, "main", "Explique esta pasta")]);

    git.git(&["worktree", "add", "../tree", "main"]).await;
    let worktree = Sessions::of(&git.root().with_file_name("tree"));
    worktree.write(
        "worktree",
        &[
            worktree.prompt(-5, "feature", "Crie um carrinho"),
            worktree.write_file(-4, "feature", "src/cart.rs"),
        ],
    );

    let found = candidates(&app, &repository).await;

    assert_eq!(ids(&found), ["worktree", "subfolder"]);
    assert_eq!(found["suggested"], "worktree");
}

#[laravel::test(app = with_sessions)]
async fn broken_files_and_unknown_records_do_not_get_in_the_way(app: Application) {
    let (git, repository) = repository_with_feature().await;
    let sessions = Sessions::of(git.root());
    let prompt = sessions.prompt(-5, "feature", "Crie um carrinho");
    let edit = sessions.write_file(-4, "feature", "src/cart.rs");

    sessions.write_raw(
        "broken",
        &format!("not json\n{{\"type\":\"user\",\n[]\n{{\"type\":\"from-the-future\",\"x\":1}}\n{prompt}\n{edit}\n{{\"type\":\"assi"),
    );
    sessions.write_raw("garbage", "\u{0}\u{1} nothing here\n");
    sessions.write_raw("empty", "");

    let found = candidates(&app, &repository).await;

    assert_eq!(ids(&found), ["broken"]);
    assert_eq!(found["suggested"], "broken");
}

#[laravel::test(app = with_sessions)]
async fn the_sessions_of_the_panel_itself_are_left_out(app: Application) -> laravel::Result<()> {
    let (git, repository) = repository_with_feature().await;
    let sessions = Sessions::of(git.root());

    for id in ["explained", "applied"] {
        sessions.write(id, &[sessions.prompt(-5, "feature", "Uma tarefa")]);
    }

    // Its run is gone from the database...
    sessions.write(
        "forgotten",
        &[sessions.prompt(-5, "feature", &format!("{} Explique o passo.", app::sessions::HELPING))],
    );

    for (session_id, purpose) in [("explained", RunPurpose::Explain), ("applied", RunPurpose::ApplyBatch)] {
        create!(AgentRun {
            purpose,
            command: "claude -p",
            session_id
        })
        .await?;
    }

    assert_eq!(ids(&candidates(&app, &repository).await), ["applied"]);

    open_review(&app, &repository, "explained")
        .await
        .assert_redirect_back_with_errors(&["session_id"]);

    Ok(())
}

#[laravel::test(app = with_sessions)]
async fn branches_that_cannot_be_compared_have_no_sessions(app: Application) {
    let (git, repository) = repository_with_feature().await;
    let sessions = Sessions::of(git.root());
    sessions.write("any", &[sessions.prompt(-5, "feature", "Crie um carrinho")]);

    for (base, head) in [("main", "missing"), ("feature", "main"), ("", "")] {
        app.get(format!(
            "/review-form/sessions?repository={}&base={base}&head={head}",
            repository.id
        ))
        .await
        .assert_ok()
        .assert_json(json!({ "sessions": [], "suggested": null }));
    }
}

#[laravel::test(app = with_sessions)]
async fn opening_a_review_imports_what_was_asked_for_the_branch(app: Application) -> laravel::Result<()> {
    let (git, repository) = repository_with_feature().await;
    let sessions = Sessions::of(git.root());
    sessions.write(
        "made-it",
        &[
            sessions.prompt(-90, "main", "Arrume o rodapé"),
            sessions.tool(-85, "footer", "Skill", json!({ "skill": "frontend" })),
            sessions.prompt(-60, "main", "Planeje um carrinho"),
            sessions.tool(-55, "main", "ExitPlanMode", json!({ "plan": "# Rascunho" })),
            sessions.tool(
                -50,
                "main",
                "ExitPlanMode",
                json!({ "plan": "# Carrinho\n\n1. Criar `Cart`" }),
            ),
            sessions.prompt(-40, "main", "Pode fazer"),
            sessions.tool(-35, "feature", "Skill", json!({ "skill": "testing" })),
            sessions.tool(-34, "feature", "Skill", json!({ "skill": "testing" })),
            sessions.write_file(-30, "feature", "src/cart.rs"),
            sessions.prompt(20, "main", "Agora atualize o README"),
        ],
    );

    let _queue = queue::fake();
    let response = open_review(&app, &repository, "made-it").await;
    let review = Review::query().first_or_fail().await?;
    response.assert_redirect_to_route(reviews::show, &review);

    // The page waits for the script and for the adherence at once...
    let round = review.rounds().first_or_fail().await?;
    assert_eq!(round.adherence_status, Some(AdherenceStatus::Generating));

    assert_eq!(review.agent, Some(ReviewedAgent::ClaudeCode));
    assert_eq!(review.agent_session_id.as_deref(), Some("made-it"));
    assert_eq!(
        review.session_match_reason.as_deref(),
        Some("mesma branch, editou 1 de 2 arquivos do diff, último commit feito durante a sessão")
    );

    app.get(&route!(reviews::show, &review)?)
        .await
        .assert_ok()
        .assert_inertia()
        .missing("review.intent")
        .has_count("intent.requests", 2)
        .equals("intent.requests.0.text", "Planeje um carrinho")
        .equals("intent.requests.1.text", "Pode fazer")
        .equals("intent.plan", "# Carrinho\n\n1. Criar `Cart`")
        .equals("intent.skills", json!(["frontend", "testing"]))
        .equals("intent.left_out", 2);

    Ok(())
}

#[laravel::test(app = with_sessions)]
async fn only_what_the_person_wrote_counts_as_a_request(app: Application) -> laravel::Result<()> {
    let (git, repository) = repository_with_feature().await;
    let sessions = Sessions::of(git.root());
    let user = |minutes: i64, content: Value, fields: Value| {
        with(sessions.record("user", minutes, "feature", content), fields)
    };
    let queued = |minutes: i64, text: &str, kind: &str| {
        with(
            sessions.record("attachment", minutes, "feature", json!([])),
            json!({ "attachment": { "type": "queued_command", "prompt": text, "origin": { "kind": kind } } }),
        )
    };

    sessions.write(
        "made-it",
        &[
            user(-60, json!("Caveat"), json!({ "isMeta": true })),
            user(
                -59,
                json!("<command-name>/model</command-name>\n<command-args>opus</command-args>"),
                json!({ "rowSource": "local" }),
            ),
            user(-58, json!("<local-command-stdout>ok</local-command-stdout>"), json!({})),
            user(
                -50,
                json!([
                    { "type": "text", "text": "<ide_opened_file>src/lib.rs</ide_opened_file>" },
                    { "type": "text", "text": "Crie um carrinho" },
                    { "type": "image", "source": {} },
                ]),
                json!({ "origin": { "kind": "human" } }),
            ),
            user(-49, json!([{ "type": "tool_result", "content": "ok" }]), json!({})),
            user(-48, json!("[Request interrupted by user]"), json!({})),
            user(-47, json!("Crie um carrinho"), json!({})),
            user(-46, json!("Faça a tarefa do subagente"), json!({ "isSidechain": true })),
            user(-45, json!("This session is being continued…"), json!({ "isCompactSummary": true })),
            user(
                -44,
                json!("<task-notification>done</task-notification>"),
                json!({ "origin": { "kind": "task-notification" } }),
            ),
            queued(-43, "<task-notification>done</task-notification>", "task-notification"),
            queued(-42, "Some os itens também", "human"),
            user(
                -41,
                json!("<command-message>executar</command-message>\n<command-name>/executar</command-name>\n<command-args>T13</command-args>"),
                json!({}),
            ),
        ],
    );

    open_review(&app, &repository, "made-it").await;

    let intent = Review::query().first_or_fail().await?.intent.expect("the intent");
    let requests: Vec<&str> = intent.requests.iter().map(|request| request.text.as_str()).collect();

    assert_eq!(requests, ["Crie um carrinho", "Some os itens também", "/executar T13"]);

    Ok(())
}

#[laravel::test(app = with_sessions)]
async fn a_session_picked_from_another_branch_brings_every_request(app: Application) -> laravel::Result<()> {
    let (git, repository) = repository_with_feature().await;
    let sessions = Sessions::of(git.root());
    sessions.write(
        "detached",
        &[
            sessions.prompt(-30, "HEAD", "Crie um carrinho"),
            sessions.prompt(-20, "HEAD", "Some os itens"),
        ],
    );

    open_review(&app, &repository, "detached").await;

    let intent = Review::query().first_or_fail().await?.intent.expect("the intent");

    assert_eq!((intent.requests.len(), intent.left_out), (2, 0));

    Ok(())
}

#[laravel::test(app = with_sessions)]
async fn a_review_can_go_on_without_a_session_but_not_with_an_unknown_one(app: Application) -> laravel::Result<()> {
    let (_git, repository) = repository_with_feature().await;

    open_review(&app, &repository, "../../secret")
        .await
        .assert_redirect_back_with_errors(&["session_id"])
        .assert_invalid_messages(&[(
            "session_id",
            "Esta sessão não foi encontrada. Escolha outra ou siga sem sessão.",
        )]);
    app.assert_database_empty("reviews").await;

    open_review(&app, &repository, "").await;

    let review = Review::query().first_or_fail().await?;

    assert_eq!(review.agent_session_id, None);
    assert_eq!(review.intent, None);
    assert_eq!(review.rounds().first_or_fail().await?.adherence_status, None);

    Ok(())
}

#[laravel::test(app = with_sessions)]
async fn a_patch_suggests_the_session_by_its_files_and_date(app: Application) -> laravel::Result<()> {
    let (git, repository) = repository_with_feature().await;
    let sessions = Sessions::of(git.root());
    sessions.write(
        "made-it",
        &[
            sessions.prompt(-30, "somewhere", "Crie um carrinho"),
            sessions.write_file(-20, "somewhere", "src/cart.rs"),
            sessions.write_file(-15, "elsewhere", "src/total.rs"),
            sessions.prompt(10, "elsewhere", "Agora some tudo"),
        ],
    );
    sessions.write("other", &[sessions.prompt(-3000, "feature", "Outra coisa")]);
    let patch = git.format_patch(1).await;
    let id = repository.id.to_string();

    let response = app
        .post("/review-form/patch")
        .form([("repository_id", id.as_str()), ("patch", patch.as_str())])
        .await;
    response.assert_ok();
    let summary: Value = serde_json::from_str(&response.text())?;
    assert_eq!(ids(&summary)[0], "made-it");
    assert_eq!(summary["suggested"], "made-it");

    // Nobody knows the branch, so everything asked in the session counts...
    let _queue = queue::fake();
    app.post("/reviews")
        .form([
            ("repository_id", id.as_str()),
            ("source_type", "patch"),
            ("patch", patch.as_str()),
            ("name", "Carrinho"),
            ("session_id", "made-it"),
        ])
        .await;
    let review = Review::query().first_or_fail().await?;
    let intent = review.intent.as_ref().expect("the intent");
    assert_eq!(review.agent_session_id.as_deref(), Some("made-it"));
    assert_eq!(intent.requests.len(), 2);
    assert_eq!(intent.left_out, 0);
    assert_eq!(
        review.rounds().first_or_fail().await?.adherence_status,
        Some(AdherenceStatus::Generating)
    );

    Ok(())
}
