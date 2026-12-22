mod sessions;

use std::collections::HashSet;
use std::path::PathBuf;

use serde_json::Value;

use crate::agents::program;
use crate::agents::{Activity, ActivityKind, Agent, AgentEvent, Finish, Model, Parser, Permissions, Session, Task};
use crate::config::agents::Agents;

/// Claude Code, run headless with `claude -p` and read from its `stream-json` output.
#[derive(Clone, Debug)]
pub struct ClaudeCode {
    binary: String,
    /// Where Claude Code keeps its sessions.
    config_dir: PathBuf,
}

/// The tool Claude Code calls to hand back an answer that follows `--json-schema`: plumbing, not something the
/// agent did.
const STRUCTURED_OUTPUT_TOOL: &str = "StructuredOutput";

/// Claude Code's aliases, which always point to the latest version of each model.
const MODELS: &[Model] = &[
    Model {
        id: "sonnet",
        label: "Sonnet",
    },
    Model {
        id: "haiku",
        label: "Haiku",
    },
    Model {
        id: "opus",
        label: "Opus",
    },
    Model {
        id: "fable",
        label: "Fable",
    },
];

/// The tools that change files. No review task may have them.
const EDIT_TOOLS: &str = "Edit,Write,NotebookEdit";

impl ClaudeCode {
    pub fn new(binary: impl Into<String>) -> Self {
        Self {
            binary: binary.into(),
            config_dir: std::env::home_dir().unwrap_or_default().join(".claude"),
        }
    }

    /// Claude Code as the panel is configured to run it.
    pub fn configured() -> Self {
        let config = laravel::config();
        let config = config.section::<Agents>();
        let mut agent = Self::new(program::runnable(&config.claude_binary));

        if let Some(config_dir) = &config.claude_config_dir {
            agent.config_dir = config_dir.into();
        }

        agent
    }
}

impl Agent for ClaudeCode {
    type Parser = StreamJson;

    fn name(&self) -> &'static str {
        "Claude Code"
    }

    fn command(&self, task: &Task) -> Vec<String> {
        let mut command: Vec<String> = [
            &self.binary,
            "-p",
            "--output-format",
            "stream-json",
            "--verbose",
            "--include-partial-messages",
        ]
        .map(str::to_owned)
        .to_vec();

        // Each list goes as one comma-separated value: these options take several values, and a later
        // argument could be read as one more tool.
        let (mode, tools, allowed, disallowed) = match task.permissions {
            Permissions::ReadOnly => ("dontAsk", "Read,Grep,Glob", None, Some(format!("Bash,{EDIT_TOOLS}"))),
            Permissions::ReadAndCommands => (
                "dontAsk",
                "Read,Grep,Glob,Bash",
                Some("Bash"),
                Some(EDIT_TOOLS.to_owned()),
            ),
            Permissions::Edit => ("acceptEdits", "default", Some("Bash"), None),
        };

        command.extend(["--permission-mode", mode, "--tools", tools].map(str::to_owned));

        if let Some(allowed) = allowed {
            command.extend(["--allowedTools".to_owned(), allowed.to_owned()]);
        }

        if let Some(disallowed) = disallowed {
            command.extend(["--disallowedTools".to_owned(), disallowed]);
        }

        if let Some(model) = &task.model {
            command.extend(["--model".to_owned(), model.clone()]);
        }

        if let Some(session_id) = &task.resume {
            command.extend(["--resume".to_owned(), session_id.clone()]);
        }

        if let Some(schema) = &task.output_schema {
            command.extend(["--json-schema".to_owned(), schema.to_string()]);
        }

        command
    }

    fn version_command(&self) -> Vec<String> {
        vec![self.binary.clone(), "--version".to_owned()]
    }

    fn parse_version(&self, output: &str) -> Option<String> {
        // `2.1.353 (Claude Code)`
        let version = output.split_whitespace().next()?;

        version
            .split('.')
            .all(|part| !part.is_empty() && part.chars().all(|char| char.is_ascii_digit()))
            .then(|| version.to_owned())
    }

    fn minimum_version(&self) -> &'static str {
        // Lists for `--tools` and the permission flags in a single comma-separated value work from this version on.
        "2.1.337"
    }

    fn models(&self) -> &'static [Model] {
        MODELS
    }

    fn activity(&self, tool: &str, input: &Value) -> Activity {
        let (kind, field) = match tool {
            "Bash" => (ActivityKind::Command, "command"),
            "Read" => (ActivityKind::Read, "file_path"),
            "Grep" | "Glob" => (ActivityKind::Search, "pattern"),
            "Edit" | "Write" => (ActivityKind::Edit, "file_path"),
            "NotebookEdit" => (ActivityKind::Edit, "notebook_path"),
            _ => (ActivityKind::Other, ""),
        };

        Activity {
            kind,
            detail: input[field].as_str().unwrap_or(tool).to_owned(),
        }
    }

    fn sessions(&self, folders: &[PathBuf], ignored: &HashSet<String>) -> Vec<Session> {
        let mut files = sessions::files(&self.config_dir, folders);
        files.retain(|(id, _)| !ignored.contains(id));

        sessions::read_all(&files, folders)
    }

    fn session(&self, folders: &[PathBuf], id: &str) -> Option<Session> {
        sessions::files(&self.config_dir, folders)
            .into_iter()
            .filter(|(candidate, _)| candidate == id)
            .find_map(|(id, path)| sessions::read(&id, &path, folders))
    }
}

/// Reads Claude Code's `--output-format stream-json`: one JSON object per line.
#[derive(Debug, Default)]
pub struct StreamJson {
    /// Calls to the structured output tool, whose results are left out too.
    hidden_calls: HashSet<String>,
}

impl Parser for StreamJson {
    fn parse_line(&mut self, line: &str) -> Vec<AgentEvent> {
        let Ok(message) = serde_json::from_str::<Value>(line.trim()) else {
            return Vec::new();
        };

        match message["type"].as_str() {
            Some("system") if message["subtype"] == "init" => message["session_id"]
                .as_str()
                .map(|session_id| AgentEvent::Started {
                    session_id: session_id.to_owned(),
                })
                .into_iter()
                .collect(),
            Some("stream_event") => text_delta(&message["event"]).into_iter().collect(),
            Some("assistant") => self.tool_calls(&message),
            Some("user") => self.tool_results(&message),
            Some("result") => vec![AgentEvent::Finished(finish(&message))],
            _ => Vec::new(),
        }
    }

    fn is_partial(&self, line: &str) -> bool {
        serde_json::from_str::<Value>(line.trim()).is_ok_and(|message| message["type"] == "stream_event")
    }
}

impl StreamJson {
    /// The answer's text arrives piece by piece in stream events, so only the tool calls are read from the
    /// assistant's whole messages.
    fn tool_calls(&mut self, message: &Value) -> Vec<AgentEvent> {
        content(message)
            .filter(|block| block["type"] == "tool_use")
            .filter_map(|block| {
                let id = block["id"].as_str()?.to_owned();
                let name = block["name"].as_str()?.to_owned();

                if name == STRUCTURED_OUTPUT_TOOL {
                    self.hidden_calls.insert(id);
                    return None;
                }

                Some(AgentEvent::ToolCall {
                    id,
                    name,
                    input: block["input"].clone(),
                })
            })
            .collect()
    }

    fn tool_results(&self, message: &Value) -> Vec<AgentEvent> {
        content(message)
            .filter(|block| block["type"] == "tool_result")
            .filter_map(|block| {
                let id = block["tool_use_id"].as_str()?.to_owned();

                (!self.hidden_calls.contains(&id)).then(|| AgentEvent::ToolResult {
                    id,
                    output: tool_output(&block["content"]),
                    is_error: block["is_error"].as_bool().unwrap_or(false),
                })
            })
            .collect()
    }
}

fn content(message: &Value) -> impl Iterator<Item = &Value> {
    message["message"]["content"].as_array().into_iter().flatten()
}

fn text_delta(event: &Value) -> Option<AgentEvent> {
    let delta = &event["delta"];

    (event["type"] == "content_block_delta" && delta["type"] == "text_delta").then(|| AgentEvent::Text {
        text: delta["text"].as_str().unwrap_or_default().to_owned(),
    })
}

/// A tool result is plain text, or a list of blocks of which only the text ones matter here.
fn tool_output(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(blocks) => blocks
            .iter()
            .filter_map(|block| block["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

fn finish(result: &Value) -> Finish {
    let text = result["result"].as_str().unwrap_or_default().to_owned();
    let failed = result["is_error"].as_bool().unwrap_or(false) || result["subtype"] != "success";

    let error = failed.then(|| {
        let errors: Vec<&str> = result["errors"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();

        if !errors.is_empty() {
            errors.join("\n")
        } else if !text.is_empty() {
            text.clone()
        } else {
            format!(
                "Claude Code terminou com erro ({}).",
                result["subtype"].as_str().unwrap_or("sem detalhes")
            )
        }
    });

    Finish {
        session_id: result["session_id"].as_str().map(str::to_owned),
        text,
        structured_output: result
            .get("structured_output")
            .filter(|value| !value.is_null())
            .cloned(),
        error,
    }
}
