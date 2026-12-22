use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("reviews", |table| {
            // None in the reviews opened before it was kept.
            table.string("model").nullable();
        })
        .await
}
