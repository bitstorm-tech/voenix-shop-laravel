use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // One row per stalled row a scan saw; resolved ones stay as history. `order_id` has no foreign
    // key: a record of what a scan saw must never stop an order from being deleted...
    tx.schema()
        .create("operations_findings", |table| {
            table.id();
            table.enumeration(
                "kind",
                [
                    "PAYMENT_UNRESOLVED",
                    "PAYMENT_PAID_ORDER_UNPAID",
                    "PAYMENT_CHARGEBACK",
                    "PRODUCTION_REQUEST_STALLED",
                    "JOB_GENERATION_STALLED",
                    "JOB_WITHOUT_DESTINATION",
                    "DELIVERY_STALLED",
                    "SPOD_SUBMISSION_STALLED",
                    "SPOD_QUARANTINED",
                    "SPOD_REMOTE_ATTENTION",
                    "SHIPMENT_OVERDUE",
                    "SUPPLIER_WITHOUT_DESTINATION",
                ],
            );
            table.enumeration("subject_type", ["PAYMENT", "REQUEST", "JOB", "DELIVERY", "SUPPLIER"]);
            table.big_integer("subject_id");
            table.big_integer("order_id").nullable().index();
            table.timestamp("since");
            table.integer("attempt_count").nullable();
            table.string("last_error_code").length(64).nullable();
            table.timestamp("first_seen_at");
            table.timestamp("last_seen_at");
            table.timestamp("alerted_at").nullable();
            table.timestamp("resolved_at").nullable();
        })
        .await?;

    // One open finding per kind and subject; one that resolved and reappears is a new row...
    tx.query(
        "CREATE UNIQUE INDEX operations_findings_open_unique
            ON operations_findings (kind, subject_type, subject_id) WHERE resolved_at IS NULL",
    )
    .statement()
    .await?;

    Ok(())
}
