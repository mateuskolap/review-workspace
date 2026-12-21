use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("agent_runs", |table| {
            table.id();
            // Runs outside a review, such as the diagnostics test run, have no review.
            table.foreign_id("review_id").nullable().constrained().cascade_on_delete();
            table.string("purpose");
            table.string("status").default("queued");
            table.text("command");
            table.string("session_id").nullable();
            table.text("log").default("");
            table.text("error").nullable();
            table.timestamp("started_at").nullable();
            table.timestamp("finished_at").nullable();
            table.timestamps();

            table.index(["review_id", "purpose"]);
        })
        .await
}
