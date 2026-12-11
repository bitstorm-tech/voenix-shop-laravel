use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // An admin who moves an order by hand must say why; only those events carry a note.
    tx.schema()
        .alter("order_events", |table| {
            table.text("note").nullable();
        })
        .await?;
    tx.query(
        "ALTER TABLE order_events
            ADD CONSTRAINT order_events_note_check CHECK (note IS NULL OR char_length(note) BETWEEN 1 AND 1000)",
    )
    .statement()
    .await?;

    // A cancelled order's production stops: every stage skips a request that has `cancelled_at`.
    tx.schema()
        .alter("production_requests", |table| {
            table.timestamp("cancelled_at").nullable();
        })
        .await?;

    Ok(())
}
