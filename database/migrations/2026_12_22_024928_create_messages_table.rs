use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("messages", |table| {
            table.id();
            table.foreign_id("conversation_id").constrained().cascade_on_delete();
            table.string("role");
            table.text("content").default("");
            table.json("events").default("[]");
            table.string("status").default("ready");
            table.text("error").nullable();
            table.string("model").nullable();
            table.timestamps();

            table.index("conversation_id");
        })
        .await
}
