use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("steps", |table| {
            table.id();
            table.foreign_id("round_id").references("review_rounds").cascade_on_delete();
            table.integer("position");
            table.string("kind");
            table.string("language").nullable();
            table.string("file_path");
            table.string("symbol_name").nullable();
            table.string("symbol_kind").nullable();
            table.string("change_type");
            table.text("diff");
            table.integer("lines_changed");
            table.timestamps();

            table.unique(["round_id", "position"]);
        })
        .await
}
