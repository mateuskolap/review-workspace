use std::path::{MAIN_SEPARATOR, is_separator};
use std::time::Duration;

use laravel::task;
use tokio::sync::mpsc::{self, UnboundedReceiver};

use crate::agents::{self, ActivityKind, Agent, AgentEvent, Outcome, Task};
use crate::models::{RunPurpose, ToolStatus, ToolUse};

/// How much of the end of a command's output the message keeps, in characters.
const OUTPUT_LIMIT: usize = 4_000;

/// An answer so far.
#[derive(Debug, Default)]
pub struct Progress {
    /// The agent's session, once it starts.
    pub session_id: Option<String>,
    pub content: String,
    pub events: Vec<ToolUse>,
}

/// Where what the agent writes is kept as it grows, for the page to show it as it comes.
pub trait Draft: Send {
    fn save(&mut self, progress: &Progress) -> impl Future<Output = laravel::Result<()>> + Send;
}

/// Runs the agent while saving what it does into `draft`, at most once every `save_every`. The inner result is the
/// agent's; the outer one fails when the draft can't be saved.
pub async fn run_into<A: Agent + Sync>(
    agent: &A,
    purpose: RunPurpose,
    review_id: u64,
    task: Task,
    draft: &mut impl Draft,
    save_every: Duration,
) -> laravel::Result<(laravel::Result<Outcome>, Progress)> {
    let (sender, receiver) = mpsc::unbounded_channel();
    let root = task.working_dir.display().to_string();

    let (outcome, progress) = tokio::join!(
        agents::run(agent, purpose, Some(review_id), task, move |event| {
            let _ = sender.send(event.clone());
        }),
        follow(agent, receiver, draft, &root, save_every),
    );

    Ok((outcome, progress?))
}

/// Follows the agent's events until the run ends.
async fn follow(
    agent: &impl Agent,
    mut events: UnboundedReceiver<AgentEvent>,
    draft: &mut impl Draft,
    root: &str,
    save_every: Duration,
) -> laravel::Result<Progress> {
    let mut progress = Progress::default();
    let mut unsaved = false;
    let mut save = tokio::time::interval(save_every);

    loop {
        task::select! {
            event = events.recv() => {
                let Some(event) = event else { break };
                progress.apply(agent, event, root);
                unsaved = true;
            }
            _ = save.tick(), if unsaved => {
                draft.save(&progress).await?;
                unsaved = false;
            }
        }
    }

    // Whatever comes next, such as a failure, keeps what was written until here...
    if unsaved {
        draft.save(&progress).await?;
    }

    Ok(progress)
}

impl Progress {
    /// What the agent wrote, or `answer` when it only reported it at the end.
    pub fn content_or(&self, answer: String) -> String {
        if self.content.trim().is_empty() {
            answer
        } else {
            self.content.clone()
        }
    }

    fn apply(&mut self, agent: &impl Agent, event: AgentEvent, root: &str) {
        match event {
            AgentEvent::Started { session_id } => self.session_id = Some(session_id),
            AgentEvent::Text { text } => self.write(&text),
            AgentEvent::ToolCall { id, name, input } => {
                let activity = agent.activity(&name, &input);

                self.events.push(ToolUse {
                    id,
                    kind: activity.kind,
                    detail: relative(&activity.detail, root),
                    output: None,
                    status: ToolStatus::Running,
                    position: self.length(),
                });
            }
            AgentEvent::ToolResult { id, output, is_error } => {
                if let Some(event) = self.events.iter_mut().find(|event| event.id == id) {
                    event.status = if is_error { ToolStatus::Failed } else { ToolStatus::Done };

                    // What a file or a search holds is a click away in the repository; a command's output is not...
                    if event.kind == ActivityKind::Command || is_error {
                        event.output = ending(output.trim());
                    }
                }
            }
            AgentEvent::Finished(_) => {}
        }
    }

    /// Appends text, starting a paragraph when the AI goes back to writing after using a tool.
    fn write(&mut self, text: &str) {
        let resumes = self
            .events
            .last()
            .is_some_and(|event| event.position == self.length() && event.position > 0);

        if resumes && !self.content.ends_with("\n\n") {
            self.content.push_str("\n\n");
        }

        self.content.push_str(text);
    }

    fn length(&self) -> usize {
        self.content.encode_utf16().count()
    }
}

/// A file of the repository by its path inside it, as the rest of the panel shows it.
fn relative(detail: &str, root: &str) -> String {
    detail
        .strip_prefix(root)
        .and_then(|path| path.strip_prefix(is_separator))
        .map_or_else(|| detail.to_owned(), |path| path.replace(MAIN_SEPARATOR, "/"))
}

/// The end of a long output, where test runners put the result.
fn ending(output: &str) -> Option<String> {
    if output.is_empty() {
        return None;
    }

    let excess = output.chars().count().saturating_sub(OUTPUT_LIMIT);

    if excess == 0 {
        return Some(output.to_owned());
    }

    Some(format!("[…]\n{}", output.chars().skip(excess).collect::<String>()))
}
