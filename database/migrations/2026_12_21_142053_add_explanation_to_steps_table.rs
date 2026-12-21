use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("steps", |table| {
            table.json("explanation").nullable();
            // None until the reviewer asks for an explanation.
            table.string("explanation_status").nullable();
            table.text("explanation_error").nullable();
        })
        .await
}
