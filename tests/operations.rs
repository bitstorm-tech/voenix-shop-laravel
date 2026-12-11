use app::models::{
    CancelledBy, CreateState, FindingKind, MailKind, ManualChange, OperationsFinding, Order, OrderEvent,
    OrderEventKind, OrderStatus, Payment, PaymentStatus, ProductionChannel, ProductionDelivery, ProductionDestination,
    ProductionJob, ProductionRequest, ProductionSpodOrder, RemoteState, Supplier, User,
};
use app::support::{operations, payments, production};
use app::testing::{outbox, outbox_html};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;

fn app_with_alerts() -> Application {
    app::testing::configure()
        .with_env("OPERATIONS_ALERT_EMAIL", "ops@example.com")
        .create()
}

#[laravel::test(app = app_with_alerts)]
async fn a_stalled_request_is_recorded_mailed_once_and_resolved(app: Application) -> laravel::Result<()> {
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
    let alerts = outbox(MailKind::OperationsAlert).await?;
    assert_eq!(alerts.len(), 1);
    assert_eq!(alerts[0].recipients, "ops@example.com");
    assert_eq!(
        alerts[0].content.as_ref().map(|content| content.subject.as_str()),
        Some("Betrieb: 1 neuer Befund")
    );
    assert!(outbox_html(&alerts[0]).contains(&format!("/admin/orders/{}", request.order_id)));

    request.mark_processed().await?;
    operations::scan().await?;

    let finding = OperationsFinding::find_or_fail(finding.id).await?;
    assert!(finding.resolved_at.is_some());
    assert_eq!(OperationsFinding::open_count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn without_an_alert_address_a_finding_stays_unalerted(app: Application) -> laravel::Result<()> {
    ProductionRequest::factory().create().await?;

    app.travel(16.minutes());
    operations::scan().await?;

    let finding = OperationsFinding::query().first().await?.unwrap();
    assert!(finding.alerted_at.is_none());
    assert!(outbox(MailKind::OperationsAlert).await?.is_empty());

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

#[laravel::test]
async fn a_refund_settles_a_paid_payment_of_a_cancelled_order(_app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let mut payments_of = Vec::new();
    for (by_hand, refunded_amount_cents) in [(true, 500), (true, 0), (false, 500), (false, 2000)] {
        let order = create!(Order::factory() { status: OrderStatus::Cancelled }).await?;
        if by_hand {
            let by = CancelledBy::Admin(ManualChange {
                admin_id: admin.id,
                note: "Customer withdrew".to_owned(),
            });
            OrderEvent::record(order.id, OrderEventKind::Cancelled(by)).await?;
        }
        let payment = create!(Payment::factory() {
            order: &order,
            status: PaymentStatus::Paid,
            amount_cents: 2000,
            refunded_amount_cents: refunded_amount_cents,
        })
        .await?;
        payments_of.push(payment.id);
    }

    let findings: Vec<_> = payments::findings(laravel::now().timestamp())
        .await?
        .into_iter()
        .map(|finding| (finding.kind, finding.subject_id))
        .collect();

    // A manual cancellation is settled by a partial refund, any other only by a full one.
    assert_eq!(
        findings,
        [
            (FindingKind::PaymentPaidOrderUnpaid, payments_of[1]),
            (FindingKind::PaymentPaidOrderUnpaid, payments_of[2]),
        ]
    );

    Ok(())
}

async fn spod_job(
    supplier: &Supplier,
    create_state: CreateState,
    remote_state: Option<RemoteState>,
) -> laravel::Result<ProductionJob> {
    let job = create!(ProductionJob::factory() {
        supplier: supplier,
        fulfillment_channel: ProductionChannel::Spod,
    })
    .await?;
    create!(ProductionSpodOrder {
        production_job_id: job.id,
        external_reference: remote_state.map(|_| format!("remote-{}", job.id)),
        create_state: create_state,
        remote_state: remote_state,
    })
    .await?;

    Ok(job)
}

#[laravel::test]
async fn a_stopped_production_raises_only_the_partner_findings(app: Application) -> laravel::Result<()> {
    let supplier = Supplier::factory().create().await?;
    let destination = create!(ProductionDestination::factory() { supplier: &supplier }).await?;
    let unsplit = ProductionRequest::factory().create().await?;
    let ungenerated = create!(ProductionJob::factory() { supplier: &supplier }).await?;
    let unshipped = create!(ProductionJob::factory().prepared() { supplier: &supplier }).await?;
    create!(ProductionDelivery {
        production_job_id: unshipped.id,
        production_destination_id: destination.id,
    })
    .await?;
    let quarantined = spod_job(&supplier, CreateState::OutcomeUnknown, None).await?;
    let needs_action = spod_job(&supplier, CreateState::Created, Some(RemoteState::NeedsAction)).await?;
    let cancelled_at_partner = spod_job(&supplier, CreateState::Created, Some(RemoteState::Cancelled)).await?;
    for job in [
        &ungenerated,
        &unshipped,
        &quarantined,
        &needs_action,
        &cancelled_at_partner,
    ] {
        create!(ProductionRequest {
            order_id: job.order_id,
            processed_at: laravel::now()
        })
        .await?;
    }
    for order_id in [
        unsplit.order_id,
        ungenerated.order_id,
        unshipped.order_id,
        quarantined.order_id,
        needs_action.order_id,
        cancelled_at_partner.order_id,
    ] {
        db::transaction(async |_| ProductionRequest::cancel(order_id).await).await?;
    }

    app.travel(8.days());
    let findings: Vec<_> = production::findings::findings(laravel::now().timestamp())
        .await?
        .into_iter()
        .filter(|finding| finding.kind != FindingKind::SupplierWithoutDestination)
        .map(|finding| (finding.kind, finding.subject_id))
        .collect();

    assert_eq!(
        findings,
        [
            (FindingKind::SpodQuarantined, quarantined.id),
            (FindingKind::SpodRemoteAttention, needs_action.id),
        ]
    );

    Ok(())
}
