use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("deliveries", |table| {
            table.id();
            table
                .foreign_id("round_id")
                .references("review_rounds")
                .cascade_on_delete();
            table.string("kind");
            table.text("body");
            // None to leave the choice to the agent...
            table.string("model").nullable();
            table.string("status").default("sending");
            table.text("content").default("");
            table.json("events").default("[]");
            table.text("error").nullable();
            table.json("uncommitted_before").default("[]");
            table.timestamps();

            table.index("round_id");
        })
        .await
}
