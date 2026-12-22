use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("convention_findings", |table| {
            table.id();
            table.foreign_id("step_id").references("steps").cascade_on_delete();
            table.string("skill_path");
            table.text("rule");
            table.text("message");
            // None when nothing says it: the review has no session, or the rule is from the project's instructions.
            table.boolean("skill_loaded_by_agent").nullable();

            table.index("step_id");
        })
        .await
}
