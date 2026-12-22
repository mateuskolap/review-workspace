use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("review_rounds", |table| {
            table.json("adherence").nullable();
            // None until the reviewer asks for the analysis.
            table.string("adherence_status").nullable();
            table.text("adherence_error").nullable();
        })
        .await
}
