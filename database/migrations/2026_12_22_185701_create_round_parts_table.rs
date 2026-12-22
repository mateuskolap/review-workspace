use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("round_parts", |table| {
            table.id();
            table.foreign_id("round_id").references("review_rounds").cascade_on_delete();
            table.integer("position");
            // None until the AI names it.
            table.string("title").nullable();
            table.timestamps();

            table.unique(["round_id", "position"]);
        })
        .await
}
