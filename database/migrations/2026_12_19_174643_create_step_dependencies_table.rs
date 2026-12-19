use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("step_dependencies", |table| {
            table.foreign_id("step_id").references("steps").cascade_on_delete();
            table.foreign_id("depends_on_step_id").references("steps").cascade_on_delete();

            table.unique(["step_id", "depends_on_step_id"]);
        })
        .await
}
