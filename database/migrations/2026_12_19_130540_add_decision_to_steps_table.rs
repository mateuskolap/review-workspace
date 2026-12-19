use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("steps", |table| {
            table.string("decision").default("pending");
            table.integer("time_spent_seconds").default(0);
        })
        .await
}
