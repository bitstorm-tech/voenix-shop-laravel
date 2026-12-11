use app::models::{
    FindingKind, MailKind, OperationsFinding, Order, OrderStatus, OutboxMail, PaidBy, SubjectType, User,
};
use app::support::{operations, outbox};
use laravel::db;
use laravel::http::client;
use laravel::mail::{self, Message};
use laravel::model::update;
use laravel::testing::prelude::*;

fn app_with_sweego() -> Application {
    app::testing::configure()
        .with_env("MAIL_MAILER", "sweego")
        .with_env("SWEEGO_API_KEY", "key")
        .create()
}

fn app_with_alerts() -> Application {
    app::testing::configure()
        .with_env("OPERATIONS_ALERT_EMAIL", "ops@example.com")
        .create()
}

async fn paid_order() -> laravel::Result<Order> {
    let order = Order::factory().create().await?;
    db::transaction(async |_| Order::mark_paid(order.id, PaidBy::FreeOrder).await).await?;

    Ok(order)
}

async fn only_mail() -> laravel::Result<OutboxMail> {
    Ok(OutboxMail::query().first().await?.expect("one outbox mail"))
}

#[laravel::test]
async fn a_rollback_discards_the_mail_with_the_change(_app: Application) -> laravel::Result<()> {
    let order = Order::factory().create().await?;

    let rolled_back = db::transaction(async |_| {
        Order::mark_paid(order.id, PaidBy::FreeOrder).await?;
        Err::<(), _>(laravel::abort(500))
    })
    .await;

    assert!(rolled_back.is_err());
    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Pending);
    assert_eq!(OutboxMail::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_committed_mail_goes_out_on_the_next_run_and_only_once(_app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let order = paid_order().await?;
    mail.assert_nothing_sent();

    outbox::send_due().await?;
    outbox::send_due().await?;

    mail.assert_sent_times::<Message>(1);
    mail.assert_sent_where::<Message>(|sent| {
        sent.has_to(&order.email)
            && sent.subject() == format!("Bestellbestätigung #{}", order.id)
            && sent
                .html()
                .is_some_and(|html| html.contains(&format!("/order/{}", order.access_token)))
    });
    let sent = only_mail().await?;
    assert!(sent.sent_at.is_some());
    assert_eq!(sent.attempt_count, 1);
    assert!(sent.content.is_none(), "the links in a sent mail are not kept");

    Ok(())
}

#[laravel::test(app = app_with_sweego)]
async fn a_transient_failure_retries_with_a_growing_pause_until_the_tenth(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("api.sweego.io/send", 503);
    paid_order().await?;

    outbox::send_due().await?;
    let failed = only_mail().await?;
    assert_eq!(
        (failed.attempt_count, failed.last_error_code.as_deref()),
        (1, Some("PROVIDER_HTTP_503"))
    );
    assert!(failed.next_attempt_at.unwrap() > laravel::now().plus(59.seconds()).timestamp());
    assert!(failed.failed_permanently_at.is_none());

    outbox::send_due().await?;
    assert_eq!(only_mail().await?.attempt_count, 1, "not due before its pause ends");
    app.travel(1.minutes());
    outbox::send_due().await?;
    let failed = only_mail().await?;
    assert_eq!(failed.attempt_count, 2);
    assert!(failed.next_attempt_at.unwrap() > laravel::now().plus(119.seconds()).timestamp());

    let mut failed = failed;
    update!(failed {
        attempt_count: 9,
        next_attempt_at: None::<laravel::time::Timestamp>,
    })
    .await?;
    outbox::send_due().await?;
    let failed = only_mail().await?;
    assert_eq!(failed.attempt_count, 10);
    assert!(failed.failed_permanently_at.is_some());
    assert!(failed.next_attempt_at.is_none());

    Ok(())
}

#[laravel::test(app = app_with_sweego)]
async fn sweego_gets_the_customers_name_and_the_mails_campaign(_app: Application) -> laravel::Result<()> {
    let http = client::fake().prevent_stray_requests().with("api.sweego.io/send", 200);
    let order = paid_order().await?;
    let id = only_mail().await?.id;

    outbox::send_due().await?;

    let name = format!(
        "{} {}",
        order.shipping_address.first_name, order.shipping_address.last_name
    );
    http.assert_sent(|request| {
        let body = request.data();
        request.has_header("Api-Key", "key")
            && body["recipients"] == serde_json::json!([{ "email": order.email, "name": name }])
            && body["campaign-id"] == format!("voenix-email-{id}")
    });
    assert!(only_mail().await?.sent_at.is_some());

    Ok(())
}

#[laravel::test]
async fn a_name_with_a_line_break_is_left_out(_app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let mut order = Order::factory().create().await?;
    let mut address = order.shipping_address.clone();
    address.first_name = "Ada\r\nBcc: eve@example.com".to_owned();
    update!(order {
        shipping_address: address
    })
    .await?;
    db::transaction(async |_| Order::mark_paid(order.id, PaidBy::FreeOrder).await).await?;

    outbox::send_due().await?;

    mail.assert_sent_where::<Message>(|sent| sent.has_to(&order.email) && sent.to()[0].name().is_none());
    assert!(only_mail().await?.sent_at.is_some());

    Ok(())
}

#[laravel::test(app = app_with_sweego)]
async fn a_redirect_from_sweego_is_a_failure(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().prevent_stray_requests().with(
        "api.sweego.io/send",
        client::response()
            .status(302)
            .header("location", "https://elsewhere.example/send"),
    );
    paid_order().await?;

    outbox::send_due().await?;

    let failed = only_mail().await?;
    assert_eq!(failed.last_error_code.as_deref(), Some("PROVIDER_HTTP_302"));
    assert!(failed.sent_at.is_none());

    Ok(())
}

#[laravel::test(app = app_with_sweego)]
async fn a_final_refusal_ends_the_mail_at_once(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("api.sweego.io/send", 422);
    paid_order().await?;

    outbox::send_due().await?;

    let failed = only_mail().await?;
    assert_eq!(
        (failed.attempt_count, failed.last_error_code.as_deref()),
        (1, Some("PROVIDER_HTTP_422"))
    );
    assert!(failed.failed_permanently_at.is_some());

    Ok(())
}

#[laravel::test(app = app_with_alerts)]
async fn a_failed_mail_is_a_finding_and_a_stuck_operations_alert_is_only_listed(
    _app: Application,
) -> laravel::Result<()> {
    let order = paid_order().await?;
    let mut confirmation = only_mail().await?;
    update!(confirmation {
        attempt_count: 10,
        last_error_code: "PROVIDER_HTTP_400",
        failed_permanently_at: laravel::now(),
    })
    .await?;

    operations::scan().await?;

    let finding = OperationsFinding::query().first().await?.expect("one finding");
    assert_eq!(
        (finding.kind, finding.subject_type, finding.subject_id, finding.order_id),
        (
            FindingKind::EmailFailedPermanently,
            SubjectType::Email,
            confirmation.id,
            Some(order.id)
        )
    );
    assert!(finding.alerted_at.is_some());
    let alerts = app::testing::outbox(MailKind::OperationsAlert).await?;
    assert_eq!(alerts.len(), 1);

    let mut alert = alerts[0].clone();
    update!(alert { attempt_count: 3 }).await?;
    operations::scan().await?;

    let stalled = OperationsFinding::query()
        .filter(OperationsFinding::kind.eq(FindingKind::EmailStalled))
        .first()
        .await?
        .expect("the stuck alert is listed");
    assert_eq!(stalled.subject_id, alert.id);
    assert!(stalled.alerted_at.is_none());
    assert_eq!(app::testing::outbox(MailKind::OperationsAlert).await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn the_timeline_lists_the_mails_of_the_order(app: Application) -> laravel::Result<()> {
    let order = paid_order().await?;

    app.get(format!("/admin/orders/{}", order.id))
        .acting_as(&User::factory().admin().create().await?)
        .await
        .assert_inertia()
        .has_count("timeline.mails", 1)
        .equals("timeline.mails.0.kind", "ORDER_CONFIRMATION")
        .equals("timeline.mails.0.recipients", order.email.as_str())
        .equals("timeline.mails.0.attempt_count", 0)
        .missing("timeline.mails.0.content");

    Ok(())
}
