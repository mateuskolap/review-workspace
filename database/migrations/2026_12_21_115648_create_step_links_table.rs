use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("step_links", |table| {
            table.id();
            table.foreign_id("step_id").references("steps").cascade_on_delete();
            table.string("direction");
            table.string("file_path");
            table.string("symbol_name");
            table.string("symbol_kind");
            table.integer("line");
            table.foreign_id("linked_step_id").nullable().references("steps").null_on_delete();

            table.index(["step_id", "direction"]);
        })
        .await
}
