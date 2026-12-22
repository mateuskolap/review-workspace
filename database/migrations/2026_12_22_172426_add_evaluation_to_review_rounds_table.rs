use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("review_rounds", |table| {
            // None in a round with no earlier requests to look at.
            table.string("evaluation_status").nullable();
            table.text("evaluation_error").nullable();
        })
        .await
}
