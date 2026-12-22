use std::time::Duration;

use laravel::model::update;
use laravel::task;
use tokio::sync::mpsc::UnboundedReceiver;

use crate::agents::{ActivityKind, Agent, AgentEvent};
use crate::models::{Message, ToolStatus, ToolUse};

/// How often a growing answer is saved: often enough to read as it is written, without a write per word.
const SAVE_EVERY: Duration = Duration::from_millis(250);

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

/// Follows the agent's events until the run ends, saving the answer so far into `message`.
pub async fn follow(
    agent: &impl Agent,
    mut events: UnboundedReceiver<AgentEvent>,
    mut message: Message,
    root: &str,
) -> laravel::Result<Progress> {
    let mut progress = Progress::default();
    let mut unsaved = false;
    let mut save = tokio::time::interval(SAVE_EVERY);

    loop {
        task::select! {
            event = events.recv() => {
                let Some(event) = event else { break };
                progress.apply(agent, event, root);
                unsaved = true;
            }
            _ = save.tick(), if unsaved => {
                progress.save(&mut message).await?;
                unsaved = false;
            }
        }
    }

    // Whatever comes next, such as a failure, keeps what was written until here...
    if unsaved {
        progress.save(&mut message).await?;
    }

    Ok(progress)
}

impl Progress {
    async fn save(&self, message: &mut Message) -> laravel::Result<()> {
        update!(message {
            content: &self.content,
            events: &self.events,
        })
        .await?;

        Ok(())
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
        .and_then(|path| path.strip_prefix('/'))
        .unwrap_or(detail)
        .to_owned()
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
