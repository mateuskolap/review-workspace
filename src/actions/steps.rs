use std::collections::HashMap;

use laravel::db::{self, col};
use laravel::model::{create, update};

use crate::models::{ChangeRequest, Decision, LinkDirection, RequestKind, Step, StepLink};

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

/// What each step uses among the steps of its round: the ids of the steps before it, in script order.
pub async fn dependencies(steps: &[Step]) -> laravel::Result<HashMap<u64, Vec<u64>>> {
    let ids: Vec<u64> = steps.iter().map(|step| step.id).collect();
    let links: Vec<(u64, u64)> = db::table("step_dependencies")
        .filter(col("step_id").is_in(&ids))
        .get()
        .await?;

    let mut dependencies: HashMap<u64, Vec<u64>> = HashMap::new();

    for (step, used) in links {
        dependencies.entry(step).or_default().push(used);
    }

    // Steps are saved in script order, so their ids are too...
    for used in dependencies.values_mut() {
        used.sort_unstable();
    }

    Ok(dependencies)
}

/// Who calls the step's symbols and whom they call, each in the order the analysis found them (file and line).
pub async fn links(step: &Step) -> laravel::Result<(Vec<StepLink>, Vec<StepLink>)> {
    let links = step.links().order_by(StepLink::id).get().await?;

    Ok(links
        .into_iter()
        .partition(|link| link.direction == LinkDirection::Caller))
}
