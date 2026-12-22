//! Reads the sessions Claude Code keeps in `~/.claude/projects/<folder>/<session id>.jsonl`, one JSON object per line.
//! The format is Claude Code's own and changes between versions, so whatever isn't recognized is skipped.

use std::collections::{BTreeSet, HashSet};
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use laravel::time::Timestamp;
use serde_json::Value;

use crate::agents::{Session, Turn};

/// The kinds of record worth parsing. Others, such as copies of the API requests, are most of a file's size.
const KINDS: [&str; 5] = ["user", "assistant", "attachment", "custom-title", "ai-title"];

/// What the editor or the harness adds around what the person typed.
const WRAPPERS: [&str; 4] = [
    "ide_opened_file",
    "ide_selection",
    "system-reminder",
    "browser_instruction",
];

/// How much of the first prompt names a session without a title, in characters.
const TITLE_LENGTH: usize = 80;

/// The session files of the folders, by session id. The name of a project's folder is ambiguous (`a-b` and `a/b` are
/// the same), so it only narrows the search: each session says which folder it ran in.
pub fn files(config_dir: &Path, folders: &[PathBuf]) -> Vec<(String, PathBuf)> {
    let names: Vec<String> = folders.iter().map(|folder| project_name(folder)).collect();
    let is_candidate = |project: &str| {
        names.iter().any(|name| {
            // On Windows the drive's letter comes in either case...
            project.split_at_checked(name.len()).is_some_and(|(start, rest)| {
                start.eq_ignore_ascii_case(name) && (rest.is_empty() || rest.starts_with('-'))
            })
        })
    };

    entries(&config_dir.join("projects"))
        .filter(|project| {
            project
                .file_name()
                .is_some_and(|name| is_candidate(&name.to_string_lossy()))
        })
        .flat_map(|project| entries(&project))
        .filter(|path| path.extension().is_some_and(|extension| extension == "jsonl"))
        .filter_map(|path| Some((path.file_stem()?.to_str()?.to_owned(), path)))
        .collect()
}

fn entries(folder: &Path) -> impl Iterator<Item = PathBuf> + use<> {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
}

/// Claude Code names a project's folder after its path, with everything but letters and digits turned into dashes.
fn project_name(folder: &Path) -> String {
    folder
        .to_string_lossy()
        .chars()
        .map(|char| if char.is_ascii_alphanumeric() { char } else { '-' })
        .collect()
}

/// The sessions in the files. A repository may have hundreds of megabytes of them, so several are read at once.
pub fn read_all(files: &[(String, PathBuf)], folders: &[PathBuf]) -> Vec<Session> {
    let next = AtomicUsize::new(0);
    let read_some = || {
        let mut sessions = Vec::new();

        while let Some((id, path)) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
            sessions.extend(read(id, path, folders));
        }

        sessions
    };
    let readers = thread::available_parallelism().map_or(1, |cores| cores.get().div_ceil(2));

    thread::scope(|scope| {
        let readers: Vec<_> = (0..readers).map(|_| scope.spawn(read_some)).collect();

        readers
            .into_iter()
            .flat_map(|reader| reader.join().unwrap_or_default())
            .collect()
    })
}

/// The session in the file, or none when it ran outside the folders or nobody asked anything in it.
pub fn read(id: &str, path: &Path, folders: &[PathBuf]) -> Option<Session> {
    let mut reader = Reader::default();

    for record in records(path) {
        // The session belongs where it started...
        if !reader.started
            && let Some(cwd) = record["cwd"].as_str()
        {
            if !folders.iter().any(|folder| Path::new(cwd).starts_with(folder)) {
                return None;
            }

            reader.started = true;
        }

        reader.read(&record);
    }

    // Subagents keep files of their own; only what they edited matters here...
    for subagent in entries(&path.with_extension("").join("subagents")) {
        if subagent.extension().is_some_and(|extension| extension == "jsonl") {
            records(&subagent).for_each(|record| reader.read_tools(&record));
        }
    }

    reader.finish(id)
}

fn records(path: &Path) -> impl Iterator<Item = Value> + use<> {
    File::open(path)
        .into_iter()
        .flat_map(|file| BufReader::new(file).split(b'\n'))
        .map_while(Result::ok)
        .filter(|line| is_worth_parsing(line))
        .filter_map(|line| serde_json::from_slice(&line).ok())
}

/// Turns down a line that opens with a kind that isn't read, which is cheap to tell without parsing it.
fn is_worth_parsing(line: &[u8]) -> bool {
    match line.strip_prefix(b"{\"type\":\"") {
        Some(rest) => KINDS.iter().any(|kind| {
            rest.strip_prefix(kind.as_bytes())
                .is_some_and(|rest| rest.starts_with(b"\""))
        }),
        None => !line.is_empty(),
    }
}

#[derive(Default)]
struct Reader {
    started: bool,
    custom_title: Option<String>,
    ai_title: Option<String>,
    first_at: Option<Timestamp>,
    last_at: Option<Timestamp>,
    turns: Vec<Turn>,
    edited: BTreeSet<PathBuf>,
    skills: Vec<String>,
}

impl Reader {
    fn read(&mut self, record: &Value) {
        let text = |field: &str| record[field].as_str().map(str::to_owned);

        match record["type"].as_str() {
            Some("custom-title") => self.custom_title = text("customTitle"),
            Some("ai-title") => self.ai_title = text("aiTitle"),
            Some("user" | "assistant" | "attachment") => {
                let at = record["timestamp"].as_str().and_then(|at| at.parse::<Timestamp>().ok());

                if let Some(at) = at {
                    self.first_at = Some(self.first_at.map_or(at, |first| first.min(at)));
                    self.last_at = Some(self.last_at.map_or(at, |last| last.max(at)));

                    if let Some(prompt) = prompt(record) {
                        self.start_turn(prompt, at);
                    }
                }

                if let (Some(turn), Some(branch)) = (self.turns.last_mut(), record["gitBranch"].as_str())
                    && !branch.is_empty()
                    && !turn.branches.contains(branch)
                {
                    turn.branches.insert(branch.to_owned());
                }

                if let Some(skill) = record["invokedSkill"]["name"].as_str() {
                    self.load(skill);
                }

                self.read_tools(record);
            }
            _ => {}
        }
    }

    fn start_turn(&mut self, prompt: String, sent_at: Timestamp) {
        // Sent again after an interruption, the request is still one...
        if self.turns.last().is_some_and(|turn| turn.prompt == prompt) {
            return;
        }

        self.turns.push(Turn {
            prompt,
            sent_at,
            branches: BTreeSet::new(),
            plan: None,
        });
    }

    fn read_tools(&mut self, record: &Value) {
        if record["type"] != "assistant" {
            return;
        }

        let cwd = Path::new(record["cwd"].as_str().unwrap_or("/"));
        let calls = record["message"]["content"].as_array().into_iter().flatten();

        for call in calls.filter(|block| block["type"] == "tool_use") {
            let input = &call["input"];

            match call["name"].as_str() {
                Some("Write" | "Edit" | "MultiEdit") => self.edit(cwd, input["file_path"].as_str()),
                Some("NotebookEdit") => self.edit(cwd, input["notebook_path"].as_str()),
                Some("Bash") => {
                    let command = input["command"].as_str().unwrap_or_default();

                    if writes_files(command) {
                        self.edited.extend(paths_in(command, cwd));
                    }
                }
                Some("Skill") => {
                    if let Some(skill) = input["skill"].as_str() {
                        self.load(skill);
                    }
                }
                Some("ExitPlanMode") => {
                    if let (Some(turn), Some(plan)) = (self.turns.last_mut(), input["plan"].as_str()) {
                        turn.plan = Some(plan.trim().to_owned());
                    }
                }
                _ => {}
            }
        }
    }

    fn edit(&mut self, cwd: &Path, path: Option<&str>) {
        self.edited.extend(path.map(|path| normalize(&cwd.join(path))));
    }

    fn load(&mut self, skill: &str) {
        if !self.skills.iter().any(|loaded| loaded == skill) {
            self.skills.push(skill.to_owned());
        }
    }

    fn finish(self, id: &str) -> Option<Session> {
        let title = self
            .custom_title
            .or(self.ai_title)
            .unwrap_or_else(|| shorten(&self.turns.first().map(|turn| turn.prompt.clone()).unwrap_or_default()));

        // A session where nobody asked anything, such as one opened only to log in, did no work...
        if !self.started || self.turns.is_empty() {
            return None;
        }

        Some(Session {
            id: id.to_owned(),
            title,
            started_at: self.first_at?,
            ended_at: self.last_at?,
            turns: self.turns,
            edited: self.edited,
            skills: self.skills,
        })
    }
}

fn shorten(prompt: &str) -> String {
    let line = prompt.lines().next().unwrap_or_default();

    match line.char_indices().nth(TITLE_LENGTH) {
        Some((end, _)) => format!("{}…", line[..end].trim_end()),
        None => line.to_owned(),
    }
}

/// What the person asked in the record, when it is a request of theirs: tool results, notifications, summaries of a
/// long conversation, and Claude Code's own commands (`/clear`) are user messages too.
fn prompt(record: &Value) -> Option<String> {
    let flag = |field: &str| record[field].as_bool().unwrap_or(false);

    if flag("isMeta") || flag("isSidechain") || flag("isCompactSummary") {
        return None;
    }

    // A message sent while the agent was busy is kept as an attachment...
    let (content, origin) = if record["type"] == "attachment" {
        let attachment = &record["attachment"];

        if attachment["type"] != "queued_command" || attachment["commandMode"] == "task-notification" {
            return None;
        }

        (&attachment["prompt"], &attachment["origin"])
    } else if record["type"] == "user" {
        (&record["message"]["content"], &record["origin"])
    } else {
        return None;
    };

    let text = match content {
        Value::String(text) => typed(text).to_owned(),
        Value::Array(blocks) if blocks.iter().all(|block| block["type"] != "tool_result") => blocks
            .iter()
            .filter_map(|block| block["text"].as_str())
            .map(typed)
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n"),
        _ => return None,
    };

    if text.starts_with("<command-") {
        return (record["rowSource"] != "local").then(|| slash_command(&text)).flatten();
    }

    let is_from_harness = origin["kind"].as_str().is_some_and(|kind| kind != "human")
        || ["<local-command-", "<task-notification>", "[Request interrupted by user"]
            .iter()
            .any(|mark| text.starts_with(mark));

    (!is_from_harness && !text.is_empty()).then_some(text)
}

/// The text without the wrappers put before it.
fn typed(text: &str) -> &str {
    let mut text = text.trim();

    while let Some(tag) = WRAPPERS
        .iter()
        .find(|tag| text.strip_prefix('<').is_some_and(|text| text.starts_with(**tag)))
    {
        let closing = format!("</{tag}>");

        text = text
            .find(&closing)
            .map_or("", |start| text[start + closing.len()..].trim());
    }

    text
}

/// `/name what was asked`, for a command that was asked something; without it, there is no request to show.
fn slash_command(text: &str) -> Option<String> {
    let between = |tag: &str| {
        let (_, rest) = text.split_once(&format!("<{tag}>"))?;

        Some(rest.split_once(&format!("</{tag}>"))?.0.trim())
    };
    let arguments = between("command-args").filter(|arguments| !arguments.is_empty())?;

    Some(format!("{} {arguments}", between("command-name")?))
}

/// Whether a shell command seems to change files. Agents write a lot of code through the shell, so leaving it out
/// would miss most of what some sessions did.
fn writes_files(command: &str) -> bool {
    const MARKS: [&str; 11] = [
        "sed -i",
        "perl -i",
        "perl -pi",
        "perl -0pi",
        "git add ",
        "git mv ",
        "git rm ",
        "write_text(",
        ".write(",
        "writeFileSync(",
        "tee ",
    ];

    let mut words = command.split_whitespace().peekable();
    let mut runs = true;

    while let Some(word) = words.next() {
        if runs && matches!(word, "rm" | "mv" | "cp") {
            return true;
        }

        let target = word.trim_start_matches('>');

        if target.len() < word.len() {
            let target = if target.is_empty() {
                words.peek().copied()
            } else {
                Some(target)
            };

            if target.is_some_and(|target| !target.starts_with('&') && !target.starts_with("/dev/")) {
                return true;
            }
        }

        runs = matches!(word, "&&" | "||" | "|" | "do" | "then") || word.ends_with(';');
    }

    MARKS.iter().any(|mark| command.contains(mark))
}

/// Everything in a shell command that looks like a file's path, from the folder it ran in or one it changed to.
fn paths_in(command: &str, cwd: &Path) -> HashSet<PathBuf> {
    let words: Vec<&str> = command
        .split(|char: char| !(char.is_alphanumeric() || "/._-+@[]$".contains(char)))
        .filter(|word| !word.is_empty())
        .collect();
    let mut folders = vec![cwd.to_owned()];

    for pair in words.windows(2) {
        if pair[0] == "cd" {
            folders.push(normalize(&cwd.join(pair[1])));
        }
    }

    words
        .iter()
        .filter(|word| word.contains(['/', '.']))
        .flat_map(|word| folders.iter().map(move |folder| normalize(&folder.join(word))))
        .collect()
}

/// Resolves `.` and `..` without touching the disk, as the file may be gone.
fn normalize(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();

    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            component => normalized.push(component),
        }
    }

    normalized
}
