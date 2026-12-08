use app::mail::OperationsAlert;
use app::models::{
    FindingKind, OperationsFinding, Order, OrderStatus, Payment, PaymentStatus, ProductionDestination, ProductionJob,
    ProductionRequest, Supplier,
};
use app::support::{operations, payments, production};
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

fn app_with_alerts() -> Application {
    app::testing::configure()
        .with_env("OPERATIONS_ALERT_EMAIL", "ops@example.com")
        .create()
}

#[laravel::test(app = app_with_alerts)]
async fn a_stalled_request_is_recorded_mailed_once_and_resolved(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let request = ProductionRequest::factory().create().await?;

    assert!(operations::last_scan_at().await?.is_none());
    operations::scan().await?;
    assert_eq!(OperationsFinding::open_count().await?, 0);
    let first_scan_at = operations::last_scan_at().await?.unwrap();

    app.travel(16.minutes());
    operations::scan().await?;
    operations::scan().await?;
    assert!(operations::last_scan_at().await?.unwrap() > first_scan_at);
    app.assert_database_count("operations_last_scan", 1).await;

    let finding = OperationsFinding::query().first().await?.unwrap();
    assert_eq!(
        (finding.kind, finding.order_id, finding.attempt_count),
        (FindingKind::ProductionRequestStalled, Some(request.order_id), Some(0))
    );
    assert!(finding.alerted_at.is_some());
    mail.assert_queued_times::<OperationsAlert>(1);
    mail.assert_queued_where::<OperationsAlert>(|queued| {
        queued.has_to("ops@example.com")
            && queued.subject() == "Betrieb: 1 neuer Befund"
            && queued
                .html()
                .is_some_and(|html| html.contains(&format!("/admin/orders/{}", request.order_id)))
    });

    request.mark_processed().await?;
    operations::scan().await?;

    let finding = OperationsFinding::find_or_fail(finding.id).await?;
    assert!(finding.resolved_at.is_some());
    assert_eq!(OperationsFinding::open_count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn without_an_alert_address_a_finding_stays_unalerted(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    ProductionRequest::factory().create().await?;

    app.travel(16.minutes());
    operations::scan().await?;

    let finding = OperationsFinding::query().first().await?.unwrap();
    assert!(finding.alerted_at.is_none());
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn payments_that_need_a_human_are_findings(app: Application) -> laravel::Result<()> {
    let paid_order_unpaid = create!(Payment::factory() { status: PaymentStatus::Paid }).await?;
    let paid_order = create!(Order::factory() { status: OrderStatus::Paid }).await?;
    let charged_back = create!(Payment::factory() {
        order: &paid_order,
        status: PaymentStatus::Paid,
        charged_back_amount_cents: 500,
    })
    .await?;
    let unresolved = Payment::factory().create().await?;
    let cancelled_order = create!(Order::factory() { status: OrderStatus::Cancelled }).await?;
    create!(Payment::factory() { order: &cancelled_order }).await?;

    let kinds = |findings: Vec<app::models::Finding>| {
        findings
            .into_iter()
            .map(|finding| (finding.kind, finding.subject_id))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        kinds(payments::findings(laravel::now().timestamp()).await?),
        [
            (FindingKind::PaymentPaidOrderUnpaid, paid_order_unpaid.id),
            (FindingKind::PaymentChargeback, charged_back.id),
        ]
    );

    app.travel(61.minutes());
    assert!(
        kinds(payments::findings(laravel::now().timestamp()).await?)
            .contains(&(FindingKind::PaymentUnresolved, unresolved.id))
    );

    Ok(())
}

#[laravel::test]
async fn production_reports_jobs_without_destination_and_overdue_shipments(app: Application) -> laravel::Result<()> {
    let routed = Supplier::factory().create().await?;
    create!(ProductionDestination::factory() { supplier: &routed, enabled: true }).await?;
    let unrouted = Supplier::factory().create().await?;
    let prepared = create!(ProductionJob::factory().prepared() { supplier: &routed }).await?;

    app.travel(8.days());
    let findings: Vec<_> = production::findings::findings(laravel::now().timestamp())
        .await?
        .into_iter()
        .map(|finding| (finding.kind, finding.subject_id))
        .collect();

    assert!(findings.contains(&(FindingKind::JobWithoutDestination, prepared.id)));
    assert!(findings.contains(&(FindingKind::ShipmentOverdue, prepared.id)));
    assert!(findings.contains(&(FindingKind::SupplierWithoutDestination, unrouted.id)));
    assert!(!findings.contains(&(FindingKind::SupplierWithoutDestination, routed.id)));

    Ok(())
}
