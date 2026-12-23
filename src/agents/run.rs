use std::io;
use std::time::Duration;

use laravel::model::{create, update};
use laravel::process::{OutputKind, Process, ProcessTimedOut};
use laravel::stream::StreamExt;
use laravel::task;
use serde_json::Value;

use crate::agents::environment::without_panel_settings;
use crate::agents::slots::Slot;
use crate::agents::{Agent, AgentEvent, Finish, Parser, Slots, Task};
use crate::config::agents::Agents;
use crate::models::{AgentRun, RunPurpose, RunStatus};

/// What a successful run produced.
#[derive(Clone, Debug)]
pub struct Outcome {
    pub run: AgentRun,
    pub session_id: Option<String>,
    pub text: String,
    /// The answer as JSON, present whenever the task asked for an output schema.
    pub structured_output: Option<Value>,
}

/// The agent could not do the task. The message is for the reviewer.
#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub struct AgentFailed {
    pub run_id: u64,
    pub message: String,
}

/// How often a running task tells the other processes that its place under the limit is still taken.
const SLOT_REFRESH: Duration = Duration::from_secs(20);

/// Runs `task` on the agent and records the run. Waits for a free place under the limit of simultaneous runs,
/// hands each event to `on_event` as the agent works, and returns the final answer, or [`AgentFailed`] when the
/// agent did not finish the task.
pub async fn run<A: Agent>(
    agent: &A,
    purpose: RunPurpose,
    review_id: Option<u64>,
    task: Task,
    mut on_event: impl FnMut(&AgentEvent) + Send,
) -> laravel::Result<Outcome> {
    let command = agent.command(&task);

    let mut agent_run = create!(AgentRun {
        review_id,
        purpose,
        command: command.join(" "),
    })
    .await?;

    let slots = if task.in_background {
        Slots::configured().in_background()
    } else {
        Slots::configured()
    };
    let slot = slots.acquire().await?;

    update!(agent_run {
        status: RunStatus::Running,
        started_at: laravel::now(),
    })
    .await?;

    let streamed = stream::<A>(&command, &task, &mut on_event, &slot).await;

    slot.release().await?;

    let Streamed {
        log,
        session_id,
        finish,
        failure,
    } = streamed;
    let error = failure.or_else(|| finish.as_ref().and_then(|finish| finish.error.clone()));
    let error = error.or_else(|| missing_output(&task, finish.as_ref()));
    let finish = finish.unwrap_or_default();

    update!(agent_run {
        status: if error.is_some() {
            RunStatus::Failed
        } else {
            RunStatus::Succeeded
        },
        session_id: finish.session_id.clone().or(session_id),
        log,
        error: error.clone(),
        finished_at: laravel::now(),
    })
    .await?;

    if let Some(message) = error {
        return Err(AgentFailed {
            run_id: agent_run.id,
            message,
        }
        .into());
    }

    Ok(Outcome {
        session_id: agent_run.session_id.clone(),
        run: agent_run,
        text: finish.text,
        structured_output: finish.structured_output,
    })
}

/// What the agent printed, read to the end.
struct Streamed {
    log: String,
    session_id: Option<String>,
    finish: Option<Finish>,
    /// Why the process itself failed: it did not start, timed out, or exited without a final answer.
    failure: Option<String>,
}

async fn stream<A: Agent>(
    command: &[String],
    task: &Task,
    on_event: &mut (impl FnMut(&AgentEvent) + Send),
    slot: &Slot,
) -> Streamed {
    let mut streamed = Streamed {
        log: String::new(),
        session_id: None,
        finish: None,
        failure: None,
    };

    let timeout = task
        .timeout
        .unwrap_or_else(|| laravel::config().section::<Agents>().timeout);
    let process = without_panel_settings(Process::new(command))
        .path(&task.working_dir)
        .input(task.prompt.clone())
        .timeout(timeout)
        .start();

    let mut process = match process {
        Ok(process) => process,
        Err(error) => {
            streamed.failure = Some(process_failure(&error));
            return streamed;
        }
    };

    let mut parser = A::Parser::default();
    let mut chunks = process.chunks();
    let mut pending: Vec<u8> = Vec::new();
    let mut errors = String::new();
    let mut refresh = tokio::time::interval(SLOT_REFRESH);
    refresh.tick().await;

    let mut read_line = |line: &str, streamed: &mut Streamed| {
        if line.trim().is_empty() {
            return;
        }

        if !parser.is_partial(line) {
            streamed.log.push_str(line);
            streamed.log.push('\n');
        }

        for event in parser.parse_line(line) {
            on_event(&event);

            match event {
                AgentEvent::Started { session_id } => streamed.session_id = Some(session_id),
                AgentEvent::Finished(finish) => streamed.finish = Some(finish),
                _ => {}
            }
        }
    };

    loop {
        task::select! {
            output = chunks.next() => {
                let Some(output) = output else { break };

                if output.kind() == OutputKind::Stderr {
                    errors.push_str(&output.text());
                    continue;
                }

                pending.extend_from_slice(output.bytes());

                while let Some(end) = pending.iter().position(|byte| *byte == b'\n') {
                    let line: Vec<u8> = pending.drain(..=end).collect();
                    read_line(&String::from_utf8_lossy(&line), &mut streamed);
                }
            }
            _ = refresh.tick() => {
                if let Err(error) = slot.refresh().await {
                    tracing::warn!(%error, "could not keep the agent run's slot");
                }
            }
        }
    }

    read_line(&String::from_utf8_lossy(&pending), &mut streamed);

    match process.wait().await {
        Ok(result) => {
            if errors.trim().is_empty() {
                errors = result.error_output().into_owned();
            }

            if streamed.finish.is_none() {
                streamed.failure = Some(match errors.trim() {
                    "" => match result.exit_code() {
                        Some(code) => {
                            format!("O agente terminou sem uma resposta final (código de saída {code}).")
                        }
                        // Killed, as when the panel closes while it works...
                        None => "O agente foi interrompido antes de terminar.".to_owned(),
                    },
                    errors => errors.to_owned(),
                });
            }
        }
        Err(error) => streamed.failure = Some(process_failure(&error)),
    }

    streamed.log.push_str(&errors);

    streamed
}

fn process_failure(error: &laravel::Error) -> String {
    if let Some(error) = error.downcast_ref::<io::Error>()
        && error.kind() == io::ErrorKind::NotFound
    {
        return "O programa do agente não foi encontrado. Confira se ele está instalado e no PATH.".to_owned();
    }

    if error.is::<ProcessTimedOut>() {
        return "O agente passou do tempo limite e foi interrompido.".to_owned();
    }

    error.to_string()
}

/// A task with an output schema is only done when the answer came in that shape.
fn missing_output(task: &Task, finish: Option<&Finish>) -> Option<String> {
    let finish = finish?;

    (task.output_schema.is_some() && finish.structured_output.is_none())
        .then(|| "O agente não devolveu a resposta no formato pedido.".to_owned())
}
