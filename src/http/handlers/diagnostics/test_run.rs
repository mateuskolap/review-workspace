use laravel::prelude::*;

use crate::actions;
use crate::agents::ClaudeCode;

/// Runs a small task on the agent and waits for it; the diagnostics page shows how it went.
pub async fn store() -> laravel::Result<Redirect> {
    actions::diagnostics::test_run(&ClaudeCode::configured()).await?;

    Ok(redirect!(super::show))
}
