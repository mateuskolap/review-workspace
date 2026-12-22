use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("review_rounds", |table| {
            // The step the reviewer last opened, where the review goes on; none until they open one.
            table.foreign_id("last_step_id").nullable().references("steps").null_on_delete();
        })
        .await
}
