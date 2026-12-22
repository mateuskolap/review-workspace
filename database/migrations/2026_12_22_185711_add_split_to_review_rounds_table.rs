use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("review_rounds", |table| {
            // None in the rounds made before there were estimates.
            table.integer("estimated_minutes").nullable();
            // None until the reviewer accepts or declines dividing the round.
            table.string("split").nullable();
            table.string("titles_status").nullable();
            table.text("titles_error").nullable();
            // When dividing the round, or going back, last gave its steps other numbers.
            table.timestamp("numbered_at").nullable();
        })
        .await
}
