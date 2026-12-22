use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("change_requests", |table| {
            // The last round that looked at whether the request was met; none until one opens after it was sent.
            table
                .foreign_id("evaluated_in_round_id")
                .nullable()
                .references("review_rounds")
                .null_on_delete();
            table.json("evaluation").nullable();
        })
        .await
}
