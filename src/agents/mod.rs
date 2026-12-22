//! The local coding agent, behind one interface: each agent (Claude Code now, Codex and Gemini CLI later) says how
//! to build its command line and how to read what it prints, and [`run`] does the rest the same way for all of them.

mod claude_code;
mod environment;
mod program;
mod progress;
mod run;
mod session;
mod slots;

use std::collections::HashSet;
use std::path::PathBuf;

use laravel::time::ExactDuration;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use claude_code::ClaudeCode;
pub use progress::{Draft, Progress, run_into};
pub use run::{AgentFailed, Outcome, run};
pub use session::{Session, Turn};
pub use slots::Slots;

/// What a task may do in the reviewed repository.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permissions {
    /// Read and search files. The analysis of a round's adherence.
    ReadOnly,
    /// Read files and run commands, such as the tests. Explanations, with their convention checks, and chats: everything during a review.
    ReadAndCommands,
    /// Everything, editing included. Only for the batch sent to the agent's own session.
    Edit,
}

/// One headless request to the agent.
#[derive(Clone, Debug)]
pub struct Task {
    pub prompt: String,
    /// The folder the agent works in, usually the reviewed repository.
    pub working_dir: PathBuf,
    pub permissions: Permissions,
    /// A session to continue instead of starting a new one.
    pub resume: Option<String>,
    /// The JSON Schema the agent's final answer must follow.
    pub output_schema: Option<Value>,
    /// The model to run, one of [`Agent::models`]; the agent's own default when none.
    pub model: Option<String>,
    /// Whether it starts on its own, so it leaves a place free for the tasks the reviewer asks for.
    pub in_background: bool,
    /// How long it may take; the configured limit of a run when none.
    pub timeout: Option<ExactDuration>,
}

impl Task {
    pub fn new(prompt: impl Into<String>, working_dir: impl Into<PathBuf>, permissions: Permissions) -> Self {
        Self {
            prompt: prompt.into(),
            working_dir: working_dir.into(),
            permissions,
            resume: None,
            output_schema: None,
            model: None,
            in_background: false,
            timeout: None,
        }
    }

    pub fn resume(mut self, session_id: impl Into<String>) -> Self {
        self.resume = Some(session_id.into());
        self
    }

    pub fn output_schema(mut self, schema: Value) -> Self {
        self.output_schema = Some(schema);
        self
    }

    pub fn model(mut self, model: impl Into<String>) -> Self {
        self.model = Some(model.into());
        self
    }

    pub fn in_background(mut self, in_background: bool) -> Self {
        self.in_background = in_background;
        self
    }

    pub fn timeout(mut self, timeout: ExactDuration) -> Self {
        self.timeout = Some(timeout);
        self
    }
}

/// A model the reviewer can pick for the agent's tasks.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Model {
    /// What the agent's command line takes.
    pub id: &'static str,
    /// The name the reviewer knows it by.
    pub label: &'static str,
}

/// Something the agent did while it worked, as it happened.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AgentEvent {
    /// The session the run belongs to, known as soon as the agent starts.
    Started { session_id: String },
    /// A piece of the answer's text, to append to what came before.
    Text { text: String },
    /// The agent called a tool, such as running a command or reading a file.
    ToolCall { id: String, name: String, input: Value },
    /// What a tool call gave back.
    ToolResult { id: String, output: String, is_error: bool },
    /// The run is over.
    Finished(Finish),
}

/// What a tool call did, in terms every agent shares.
#[derive(Clone, Debug, PartialEq)]
pub struct Activity {
    pub kind: ActivityKind,
    /// The command, the file, what was searched for, or the tool's name for any other.
    pub detail: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityKind {
    Command,
    Read,
    Search,
    Edit,
    Other,
}

/// How a run ended, as the agent reported it.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Finish {
    pub session_id: Option<String>,
    /// The answer's whole text.
    pub text: String,
    /// The answer as JSON, when the task asked for an output schema.
    pub structured_output: Option<Value>,
    /// Why the agent failed, when it did.
    pub error: Option<String>,
}

/// An agent CLI the panel can drive.
pub trait Agent {
    /// Reads the agent's output, one line at a time.
    type Parser: Parser + Default + Send;

    /// The agent's name, as the reviewer knows it.
    fn name(&self) -> &'static str;

    /// The command line that runs `task`, without the prompt, which goes through standard input.
    fn command(&self, task: &Task) -> Vec<String>;

    /// The command line that prints the installed version.
    fn version_command(&self) -> Vec<String>;

    /// The version number in what [`version_command`](Self::version_command) printed.
    fn parse_version(&self, output: &str) -> Option<String>;

    /// The oldest version whose flags and output the panel understands.
    fn minimum_version(&self) -> &'static str;

    /// The models the reviewer can pick, the default first.
    fn models(&self) -> &'static [Model];

    /// What a call to one of the agent's tools did.
    fn activity(&self, tool: &str, input: &Value) -> Activity;

    /// The sessions the agent keeps that ran in one of `folders`, but the `ignored` ones, by id. It reads files, which
    /// can be large, so call it where blocking is fine.
    fn sessions(&self, folders: &[PathBuf], ignored: &HashSet<String>) -> Vec<Session>;

    /// One of the sessions that ran in `folders`. It blocks too.
    fn session(&self, folders: &[PathBuf], id: &str) -> Option<Session>;
}

/// Turns the agent's output into events. It may keep state between lines.
pub trait Parser {
    fn parse_line(&mut self, line: &str) -> Vec<AgentEvent>;

    /// Whether the line only repeats, in pieces, what a later line says whole; the run's log leaves it out.
    fn is_partial(&self, _line: &str) -> bool {
        false
    }
}

/// Whether `version` is at least `minimum`, comparing the dot-separated numbers one by one.
pub fn is_at_least(version: &str, minimum: &str) -> bool {
    let numbers = |text: &str| -> Vec<u64> { text.split('.').map(|part| part.parse().unwrap_or(0)).collect() };

    numbers(version) >= numbers(minimum)
}
