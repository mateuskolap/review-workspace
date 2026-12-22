//! What the reviewed repository asks of whoever writes code in it: its `AGENTS.md` and `CLAUDE.md`, its skills, and its
//! commands, read as they are in the reviewed commit, or in the default branch when the change is a patch.

use std::path::Path;

use serde::Serialize;

use crate::git::{CommitFiles, CommitFilesError};

const INSTRUCTIONS: [&str; 2] = ["AGENTS.md", "CLAUDE.md"];
const SKILLS: [&str; 2] = [".agents/skills/", ".claude/skills/"];
const COMMANDS: &str = ".claude/commands/";

/// One of the repository's documents of conventions.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Document {
    pub path: String,
    pub kind: DocumentKind,
    pub name: String,
    /// When to use it, as a skill or a command says at its top.
    pub description: Option<String>,
    /// The text in Markdown, without the fields at the top.
    pub content: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DocumentKind {
    /// Always in force, and read by the agent on its own.
    Instructions,
    Skill,
    Command,
}

impl Document {
    fn read(path: &str, text: &str) -> Option<Self> {
        let text = text.replace("\r\n", "\n");
        let (fields, content) = split_fields(&text);
        let (kind, name) = identify(path)?;

        Some(Self {
            path: path.to_owned(),
            kind,
            name: field(fields, "name").unwrap_or(name),
            description: field(fields, "description"),
            content: content.trim().to_owned(),
        })
    }

    /// Whether it is among the skills the agent loaded in its session; none for the instructions, which no session
    /// records. The agent may know a skill by its folder instead of its name.
    pub fn is_loaded(&self, skills: &[String]) -> Option<bool> {
        if self.kind == DocumentKind::Instructions {
            return None;
        }

        let (_, id) = identify(&self.path)?;

        Some(
            skills
                .iter()
                .map(|skill| skill.trim_start_matches('/'))
                .any(|skill| skill == self.name || skill == id),
        )
    }
}

/// Where the conventions of a change are: the commit under review, or, for a patch, which has none, the last one of the
/// branch it is meant for.
pub fn files_of(
    root: &Path,
    commits: Option<(&str, &str)>,
    default_branch: &str,
) -> Result<CommitFiles, CommitFilesError> {
    match commits {
        Some((base_ref, head_ref)) => CommitFiles::open(root, base_ref, head_ref),
        None => CommitFiles::at_tip(root, default_branch),
    }
}

/// The repository's documents at the head commit: the instructions, then the skills and the commands, by path. One that
/// only repeats another is left out, as projects often keep a copy for each agent.
pub fn read(files: &CommitFiles) -> Vec<Document> {
    let mut paths: Vec<String> = files
        .paths_at_head()
        .into_iter()
        .filter(|path| identify(path).is_some())
        .collect();
    paths.sort_by_key(|path| {
        let is_command = path.starts_with(COMMANDS);

        (!INSTRUCTIONS.contains(&path.as_str()), is_command, path.clone())
    });

    let mut documents: Vec<Document> = Vec::new();

    for path in paths {
        let Some(document) = files.at_head(&path).and_then(|text| Document::read(&path, &text)) else {
            continue;
        };
        let is_repeated = documents.iter().any(|other| {
            other.content == document.content || (other.path == "AGENTS.md" && document.content == "@AGENTS.md")
        });

        if !document.content.is_empty() && !is_repeated {
            documents.push(document);
        }
    }

    documents
}

/// What the file at `path` is, and the name it goes by when it doesn't say one; none when it holds no conventions.
fn identify(path: &str) -> Option<(DocumentKind, String)> {
    if INSTRUCTIONS.contains(&path) {
        return Some((DocumentKind::Instructions, path.to_owned()));
    }

    if let Some(command) = path.strip_prefix(COMMANDS) {
        return Some((DocumentKind::Command, command.strip_suffix(".md")?.replace('/', ":")));
    }

    let folder = SKILLS
        .iter()
        .find_map(|root| path.strip_prefix(root))?
        .strip_suffix("/SKILL.md")?;

    Some((DocumentKind::Skill, folder.rsplit('/').next()?.to_owned()))
}

/// Splits the fields between `---` lines at the top of the text from the rest.
fn split_fields(text: &str) -> (&str, &str) {
    text.strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---"))
        .unwrap_or(("", text))
}

/// The value of a text field written in YAML, on one line or over several indented ones.
fn field(fields: &str, name: &str) -> Option<String> {
    let mut lines = fields
        .lines()
        .skip_while(|line| !line.strip_prefix(name).is_some_and(|rest| rest.starts_with(':')));
    let first = lines.next()?[name.len() + 1..].trim();
    let is_block = first.starts_with(['>', '|']);

    let value = (!is_block)
        .then_some(first)
        .into_iter()
        .chain(
            lines
                .take_while(|line| line.is_empty() || line.starts_with([' ', '\t']))
                .map(str::trim),
        )
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ");

    let unquoted = |quote: char| value.strip_prefix(quote)?.strip_suffix(quote);
    let value = if let Some(text) = unquoted('"') {
        text.replace("\\\"", "\"")
    } else if let Some(text) = unquoted('\'') {
        text.replace("''", "'")
    } else {
        value
    };

    (!value.is_empty()).then_some(value)
}
