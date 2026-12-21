use laravel::inertia::{self, Page, props};

use crate::actions;
use crate::agents::ClaudeCode;
use crate::config::agents::Agents;
use crate::models::{AgentRun, RunPurpose};

pub mod test_run;

/// Whether the local agent is ready: installed, in a supported version, and answering a test run.
pub async fn show() -> laravel::Result<Page> {
    let installation = actions::diagnostics::inspect(&ClaudeCode::configured()).await?;
    let max_concurrent_runs = laravel::config().section::<Agents>().max_concurrent_runs;

    let test_run = AgentRun::query()
        .filter(AgentRun::purpose.eq(RunPurpose::Diagnostic))
        .order_by(AgentRun::id.desc())
        .first()
        .await?;

    Ok(inertia::render(
        "Diagnostics/Show",
        props! { installation, max_concurrent_runs, test_run },
    ))
}
