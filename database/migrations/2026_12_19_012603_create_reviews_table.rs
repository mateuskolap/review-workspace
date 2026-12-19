use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("reviews", |table| {
            table.id();
            table.foreign_id("repository_id").constrained().cascade_on_delete();
            table.string("source_type");
            table.json("source");
            table.string("status").default("open");
            table.timestamps();

            table.index(["repository_id", "status"]);
        })
        .await
}
