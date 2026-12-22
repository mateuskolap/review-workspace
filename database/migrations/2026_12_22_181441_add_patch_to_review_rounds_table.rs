use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("review_rounds", |table| {
            // The whole patch the round came from, for the next one to compare with; none in a round made of commits.
            table.text("patch").nullable();
        })
        .await
}
