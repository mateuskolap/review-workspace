use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("review_rounds", |table| {
            table.id();
            table.foreign_id("review_id").constrained().cascade_on_delete();
            table.integer("number");
            // Patch-only rounds have no commits...
            table.string("base_ref").nullable();
            table.string("head_ref").nullable();
            table.text("diff_snapshot");
            table.json("uncommitted_files").default("[]");
            table.string("status");
            table.timestamps();

            table.unique(["review_id", "number"]);
        })
        .await
}
