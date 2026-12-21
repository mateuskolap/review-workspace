use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("steps", |table| {
            table.string("previous_file_path").nullable();
            table.string("previous_symbol_name").nullable();
        })
        .await
}
