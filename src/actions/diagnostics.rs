use std::io;

use laravel::prelude::*;
use laravel::process::Process;
use serde::Serialize;
use serde_json::json;

use crate::agents::{self, Agent, AgentFailed, Permissions, Task};
use crate::models::{AgentRun, RunPurpose};

/// Whether the agent's program is installed, and in a version the panel understands.
#[derive(Debug, Serialize)]
pub struct Installation {
    pub agent: &'static str,
    pub installed: bool,
    pub version: Option<String>,
    pub minimum_version: &'static str,
    pub supported: bool,
    /// Why the version could not be read, when the program exists but failed.
    pub error: Option<String>,
}

pub async fn inspect(agent: &impl Agent) -> laravel::Result<Installation> {
    let minimum_version = agent.minimum_version();
    let mut installation = Installation {
        agent: agent.name(),
        installed: false,
        version: None,
        minimum_version,
        supported: false,
        error: None,
    };

    let result = match Process::new(agent.version_command()).timeout(30.seconds()).run().await {
        Ok(result) => result,
        Err(error) if is_not_installed(&error) => return Ok(installation),
        Err(error) => {
            installation.error = Some(error.to_string());
            return Ok(installation);
        }
    };

    installation.installed = true;

    if !result.successful() {
        installation.error = Some(result.error_output().trim().to_owned());
        return Ok(installation);
    }

    installation.version = agent.parse_version(&result.output());
    installation.supported = installation
        .version
        .as_deref()
        .is_some_and(|version| agents::is_at_least(version, minimum_version));

    Ok(installation)
}

/// Asks the agent for a tiny structured answer, with the read-only profile, and returns the recorded run, which
/// says whether it worked. It runs in the system's temporary folder, away from any repository.
pub async fn test_run(agent: &impl Agent) -> laravel::Result<AgentRun> {
    let task = Task::new(
        "Este é um teste do painel de revisão. Responda apenas com ok igual a true, sem usar ferramentas.",
        std::env::temp_dir(),
        Permissions::ReadOnly,
    )
    .output_schema(json!({
        "type": "object",
        "properties": { "ok": { "type": "boolean" } },
        "required": ["ok"],
    }));

    match agents::run(agent, RunPurpose::Diagnostic, None, task, |_| {}).await {
        Ok(outcome) => Ok(outcome.run),
        Err(error) => match error.downcast_ref::<AgentFailed>() {
            Some(failed) => AgentRun::find_or_fail(failed.run_id).await,
            None => Err(error),
        },
    }
}

fn is_not_installed(error: &laravel::Error) -> bool {
    error
        .downcast_ref::<io::Error>()
        .is_some_and(|error| error.kind() == io::ErrorKind::NotFound)
}
