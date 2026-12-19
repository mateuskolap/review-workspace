use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("steps", |table| {
            table.foreign_id("tests_step_id").nullable().references("steps").null_on_delete();
        })
        .await
}
