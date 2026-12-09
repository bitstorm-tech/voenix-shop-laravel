use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // A mail that reports a business change is written in that change's transaction and sent
    // from here. `order_id` has no foreign key: the record of a sent mail must never stop an order
    // from being deleted...
    tx.schema()
        .create("outbox_mails", |table| {
            table.id();
            table.enumeration(
                "kind",
                [
                    "ORDER_CONFIRMATION",
                    "PRODUCER_PDF_NOTIFICATION",
                    "SHIPPING_NOTIFICATION",
                    "SPOD_OPS_ALERT",
                    "OPERATIONS_ALERT",
                    "MAGIC_COIN_REQUEST_ALERT",
                    "MAGIC_COINS_GRANTED",
                ],
            );
            table.text("recipients");
            table.big_integer("order_id").nullable().index();
            table.text("content").nullable();
            table.timestamp("created_at").use_current();
            table.timestamp("sent_at").nullable();
            table.integer("attempt_count").default(0);
            table.timestamp("next_attempt_at").nullable();
            table.timestamp("failed_permanently_at").nullable();
            table.string("last_error_code").length(64).nullable();
        })
        .await?;

    tx.query("CREATE INDEX outbox_mails_open ON outbox_mails (id) WHERE sent_at IS NULL AND failed_permanently_at IS NULL")
        .statement()
        .await?;

    tx.query(
        "ALTER TABLE operations_findings
            DROP CONSTRAINT operations_findings_kind_check,
            ADD CONSTRAINT operations_findings_kind_check CHECK (kind IN (
                'PAYMENT_UNRESOLVED', 'PAYMENT_PAID_ORDER_UNPAID', 'PAYMENT_CHARGEBACK',
                'PRODUCTION_REQUEST_STALLED', 'JOB_GENERATION_STALLED', 'JOB_WITHOUT_DESTINATION',
                'DELIVERY_STALLED', 'SPOD_SUBMISSION_STALLED', 'SPOD_QUARANTINED', 'SPOD_REMOTE_ATTENTION',
                'SHIPMENT_OVERDUE', 'SUPPLIER_WITHOUT_DESTINATION', 'EMAIL_STALLED', 'EMAIL_FAILED_PERMANENTLY'
            )),
            DROP CONSTRAINT operations_findings_subject_type_check,
            ADD CONSTRAINT operations_findings_subject_type_check CHECK (subject_type IN (
                'PAYMENT', 'REQUEST', 'JOB', 'DELIVERY', 'SUPPLIER', 'EMAIL'
            ))",
    )
    .statement()
    .await?;

    Ok(())
}
