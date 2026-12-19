use laravel::db;
use laravel::model::{create, update};

use crate::models::{ChangeRequest, Decision, RequestKind, Step};

/// Records the reviewer's decision about a step, replacing the previous one. A request for a change or a revert
/// leaves a pending request for the batch; any other decision, including going back to pending, drops it.
pub async fn decide(mut step: Step, decision: Decision, body: Option<String>) -> laravel::Result<Step> {
    let body = body.map(|body| body.trim().to_owned()).filter(|body| !body.is_empty());

    db::transaction(async |_| {
        ChangeRequest::query()
            .filter(ChangeRequest::step_id.eq(step.id))
            .delete()
            .await?;

        update!(step { decision }).await?;

        let kind = match decision {
            Decision::ChangeRequested => RequestKind::Change,
            Decision::RevertRequested => RequestKind::Revert,
            _ => return Ok(()),
        };

        create!(ChangeRequest {
            step: &step,
            kind,
            body,
        })
        .await?;

        Ok(())
    })
    .await?;

    Ok(step)
}

/// Adds the time the reviewer spent looking at the step.
pub async fn add_time(mut step: Step, seconds: u32) -> laravel::Result<()> {
    step.increment(Step::time_spent_seconds, seconds).await?;

    Ok(())
}
