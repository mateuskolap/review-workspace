use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("conversations", |table| {
            table.id();
            table.foreign_id("review_id").constrained().cascade_on_delete();
            // The conversation about the whole review has no step.
            table
                .foreign_id("step_id")
                .nullable()
                .references("steps")
                .cascade_on_delete();
            table.string("agent_session_id").nullable();
            table.timestamps();

            table.unique(["review_id", "step_id"]);
        })
        .await
}
