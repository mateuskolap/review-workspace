use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("change_requests", |table| {
            table.id();
            table.foreign_id("step_id").references("steps").cascade_on_delete();
            table.string("kind");
            table.text("body").nullable();
            table.string("status").default("pending");
            table.timestamps();

            table.index("step_id");
        })
        .await
}
