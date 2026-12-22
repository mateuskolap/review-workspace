use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("reviews", |table| {
            // All none when the review goes on without the session that made the change.
            table.string("agent").nullable();
            table.string("agent_session_id").nullable();
            table.string("session_match_reason").nullable();
            table.json("intent").nullable();
        })
        .await
}
