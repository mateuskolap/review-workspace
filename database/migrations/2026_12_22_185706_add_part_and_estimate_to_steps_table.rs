use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("steps", |table| {
            // None while the round goes as a single script.
            table.foreign_id("part_id").nullable().references("round_parts").null_on_delete();
            // None in the steps made before there were estimates.
            table.integer("estimated_seconds").nullable();
        })
        .await
}
