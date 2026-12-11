//! How an order's money is collected: starting a Mollie payment, and taking in what Mollie reports
//! about it through the webhook, a customer's refresh, or the reconciliation. The order lock is
//! always taken before the payment row, so the paths cannot deadlock each other.

use std::collections::HashSet;

use laravel::db;
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::{Dates, Timestamp};

use crate::models::{
    CancelledBy, Finding, FindingKind, Order, OrderEvent, OrderEventKind, OrderStatus, PaidBy, PaidOutcome, Payment,
    PaymentAdjustments, PaymentCause, PaymentStatus, Promotion, PromotionRejection, PromotionReservation, SubjectType,
};
use crate::support::logging::error_details;
use crate::support::mollie::{self, MolliePayment};

/// A payment under way this long without news is asked about by the reconciliation.
const RECONCILE_AFTER_MINUTES: i64 = 15;
/// A payment under way this long while its order waits is an operations finding.
const UNRESOLVED_AFTER_MINUTES: i64 = 60;

#[derive(Debug, PartialEq, Eq)]
pub enum Started {
    CheckoutUrl(String),
    PromotionRejected(PromotionRejection),
    NotStarted,
}

/// Starts the payment of a pending order, or answers the one it already has. One transaction holds
/// the order lock around "live payment? → reservation → Mollie → insert", so a second start of the
/// same order waits and answers the first one's checkout URL. The lock is held during the provider
/// call, which the adapter bounds at eight seconds.
///
/// An order whose coupon hold was released (a payment ended) reserves again first. When Mollie
/// refuses, the checkout (`cancel_on_failure`) cancels the order so the still-active cart can be
/// submitted again; a retry, whose cart is already closed, keeps the order pending and only gives
/// back a hold it took now.
pub async fn start(order_id: i64, cancel_on_failure: bool) -> laravel::Result<Started> {
    // Set once Mollie created a payment, so a failure up to and including the commit cancels it...
    let mut created_id = None;
    let started = db::transaction(async |_| {
        let Some(order) = Order::lock(order_id).await? else {
            return Ok(Started::NotStarted);
        };
        if order.status != OrderStatus::Pending || order.total_cents <= 0 {
            return Ok(Started::NotStarted);
        }
        if let Some(live) = Payment::live_of(order.id).await? {
            return Ok(Started::CheckoutUrl(live.checkout_url));
        }
        let mut reserved_now = false;
        if let Some(promotion_id) = order.promotion_id
            && !PromotionReservation::exists_for(promotion_id, order.cart_id).await?
        {
            if let Err(rejection) = Promotion::reserve(promotion_id, order.cart_id, order.user_id).await? {
                return Ok(Started::PromotionRejected(rejection));
            }
            reserved_now = true;
        }

        let Some(created) = mollie::create(&order).await else {
            if cancel_on_failure {
                Order::cancel(order.id, CancelledBy::PaymentStartRefused).await?;
            } else if reserved_now {
                PromotionReservation::release(order.cart_id).await?;
            }
            return Ok(Started::NotStarted);
        };
        created_id = Some(created.id.clone());
        let checkout_url = created.checkout_url.clone().unwrap_or_default();
        store(&order, &created, &checkout_url).await?;

        Ok(Started::CheckoutUrl(checkout_url))
    })
    .await;
    if let (Err(error), Some(created_id)) = (&started, &created_id)
        && !error.is::<db::AfterCommitError>()
        && !mollie::cancel(created_id).await
    {
        tracing::warn!(
            order_id,
            "An unused payment could not be cancelled at Mollie: it may stay open"
        );
    }

    started
}

async fn store(order: &Order, created: &MolliePayment, checkout_url: &str) -> laravel::Result<()> {
    let payment = create!(Payment {
        order_id: order.id,
        mollie_payment_id: &created.id,
        status: created.status,
        amount_cents: order.total_cents,
        checkout_url,
    })
    .await?;
    OrderEvent::record(order.id, OrderEventKind::PaymentStarted { payment_id: payment.id }).await?;
    tracing::info!(order_id = order.id, payment_id = payment.id, "Payment started");

    Ok(())
}

/// Takes in what Mollie reported about a stored payment. A status the row already has, or a row
/// that is final, changes nothing: a late `OPEN` after `PAID` leaves `PAID`. Paid with the asked
/// amount pays the order; paid with another amount is recorded but needs a human. An ended payment
/// gives the coupon hold back, so the customer may pay again.
pub async fn apply_reported(stored: &Payment, reported: &MolliePayment, cause: PaymentCause) -> laravel::Result<()> {
    if reported.status == PaymentStatus::Paid {
        let amount_matches = reported.amount_cents == stored.amount_cents;
        if !amount_matches {
            tracing::error!(
                payment_id = stored.id,
                order_id = stored.order_id,
                reported_cents = reported.amount_cents,
                stored_cents = stored.amount_cents,
                "Mollie reports a payment as paid with another amount than the shop asked for: \
                 the order is not confirmed and needs a human"
            );
        }
        let (paid, moved) = db::transaction(async |_| {
            let paid = match amount_matches {
                true => Some(Order::mark_paid(stored.order_id, PaidBy::Payment(cause)).await?),
                false => None,
            };
            let moved = move_payment(stored, PaymentStatus::Paid, cause).await?;
            record_adjustments(stored, reported, cause).await?;
            Ok((paid, moved))
        })
        .await?;
        match paid {
            // An admin may have marked the order paid by hand while this payment was under way.
            Some(PaidOutcome::AlreadyPaid) if moved => tracing::warn!(
                payment_id = stored.id,
                order_id = stored.order_id,
                amount_cents = stored.amount_cents,
                "A payment was paid for an order that was already PAID: check whether the customer paid twice"
            ),
            Some(PaidOutcome::Cancelled) if moved => tracing::error!(
                payment_id = stored.id,
                order_id = stored.order_id,
                "A payment was paid for a CANCELLED order: the amount has to be refunded by hand"
            ),
            Some(PaidOutcome::NotFound) => tracing::error!(
                payment_id = stored.id,
                order_id = stored.order_id,
                "A payment was paid for an order that does not exist"
            ),
            _ => {}
        }
    } else if reported.status.is_under_way() {
        if stored.status != reported.status {
            db::transaction(async |_| move_payment(stored, reported.status, cause).await).await?;
        }
    } else {
        db::transaction(async |_| {
            Order::lock(stored.order_id).await?;
            let moved = move_payment(stored, reported.status, cause).await?;
            if moved || stored.status == reported.status {
                Order::payment_ended(stored.order_id).await?;
            }
            Ok(())
        })
        .await?;
    }

    Ok(())
}

/// The status of the order's current payment, asked of Mollie while it is under way: the fallback
/// for a webhook that never arrived. A provider that cannot answer degrades to the stored status.
pub async fn refreshed(order_id: i64, cause: PaymentCause) -> laravel::Result<Option<PaymentStatus>> {
    let Some(stored) = Payment::current_of(&[order_id]).await?.remove(&order_id) else {
        return Ok(None);
    };
    if !stored.status.is_under_way() {
        return Ok(Some(stored.status));
    }
    let Some(reported) = mollie::find(&stored.mollie_payment_id).await else {
        tracing::warn!(
            order_id,
            "Mollie said nothing usable: the order is answered with its stored payment status"
        );
        return Ok(Some(stored.status));
    };
    apply_reported(&stored, &reported, cause).await?;

    Ok(Some(reported.status))
}

/// Asks Mollie about every payment under way for longer than a quarter of an hour, oldest first,
/// so a lost webhook is repaired without the customer opening their order.
pub async fn reconcile() -> laravel::Result<()> {
    let stale = Payment::query()
        .filter(Payment::status.is_in([PaymentStatus::Open, PaymentStatus::Pending, PaymentStatus::Authorized]))
        .filter(Payment::created_at.lt(laravel::now().minus(RECONCILE_AFTER_MINUTES.minutes()).timestamp()))
        .order_by(Payment::id)
        .pluck(Payment::order_id)
        .await?;
    for order_id in stale {
        if let Err(error) = refreshed(order_id, PaymentCause::Reconciliation).await {
            tracing::error!(
                order_id,
                error = error_details(&error),
                "The reconciliation could not refresh a payment"
            );
        }
    }

    Ok(())
}

/// The payments that need a human: one under way for over an hour while its order waits, a paid
/// one whose order is not paid until it is refunded, and one Mollie reported a chargeback on. A
/// pending order whose payment ended is an abandoned checkout, not a finding. An order an admin
/// cancelled by hand is settled by any refund, because part of it may have been produced already;
/// otherwise only a full refund settles it.
pub async fn findings(now: Timestamp) -> laravel::Result<Vec<Finding>> {
    let unresolved_before = now.minus(UNRESOLVED_AFTER_MINUTES.minutes());
    let payments = Payment::query()
        .with(Payment::order)
        .filter(
            (Payment::status.is_in([PaymentStatus::Open, PaymentStatus::Pending, PaymentStatus::Authorized])
                & Payment::created_at.lt(unresolved_before)
                & Payment::order.exists_where(Order::status.eq(OrderStatus::Pending)))
                | (Payment::status.eq(PaymentStatus::Paid)
                    & Payment::order.exists_where(Order::status.ne(OrderStatus::Paid)))
                | Payment::charged_back_amount_cents.gt(0),
        )
        .order_by(Payment::id)
        .get()
        .await?;
    let manually_cancelled: HashSet<i64> = OrderEvent::query()
        .filter(
            OrderEvent::order_id.is_in(payments.iter().map(|payment| payment.order_id).collect::<Vec<_>>())
                & OrderEvent::kind.eq("ORDER_CANCELLED")
                & OrderEvent::cause.eq("MANUAL"),
        )
        .pluck(OrderEvent::order_id)
        .await?
        .into_iter()
        .collect();

    let mut findings = Vec::new();
    for payment in payments {
        let finding = |kind, since| Finding {
            kind,
            subject_type: SubjectType::Payment,
            subject_id: payment.id,
            order_id: Some(payment.order_id),
            since,
            attempt_count: None,
            last_error_code: None,
        };
        if payment.status.is_under_way()
            && payment.order.status == OrderStatus::Pending
            && payment.created_at < unresolved_before
        {
            findings.push(finding(FindingKind::PaymentUnresolved, payment.created_at));
        }
        let refunded_enough = payment.refunded_amount_cents >= payment.amount_cents
            || (payment.refunded_amount_cents > 0
                && payment.order.status == OrderStatus::Cancelled
                && manually_cancelled.contains(&payment.order_id));
        if payment.status == PaymentStatus::Paid && payment.order.status != OrderStatus::Paid && !refunded_enough {
            findings.push(finding(FindingKind::PaymentPaidOrderUnpaid, payment.updated_at));
        }
        if payment.charged_back_amount_cents > 0 {
            findings.push(finding(FindingKind::PaymentChargeback, payment.updated_at));
        }
    }

    Ok(findings)
}

async fn move_payment(stored: &Payment, to: PaymentStatus, cause: PaymentCause) -> laravel::Result<bool> {
    let Some(from) = Payment::move_status(stored.id, to).await? else {
        return Ok(false);
    };
    let event = OrderEventKind::PaymentStatusChanged {
        cause,
        payment_id: stored.id,
        from,
        to,
    };
    OrderEvent::record(stored.order_id, event).await?;
    tracing::info!(
        order_id = stored.order_id,
        payment_id = stored.id,
        ?from,
        ?to,
        ?cause,
        "Payment status changed"
    );

    Ok(true)
}

async fn record_adjustments(stored: &Payment, reported: &MolliePayment, cause: PaymentCause) -> laravel::Result<()> {
    let PaymentAdjustments {
        refunded,
        total_refunded,
        charged_back,
        total_charged_back,
    } = Payment::record_adjustments(stored.id, reported.refunded_cents, reported.charged_back_cents).await?;
    if refunded > 0 {
        let event = OrderEventKind::PaymentRefunded {
            cause,
            payment_id: stored.id,
            amount_cents: refunded,
            total_refunded_cents: total_refunded,
        };
        OrderEvent::record(stored.order_id, event).await?;
        tracing::warn!(
            order_id = stored.order_id,
            refunded,
            total_refunded,
            "Mollie reports a refund"
        );
    }
    if charged_back > 0 {
        let event = OrderEventKind::PaymentChargeback {
            cause,
            payment_id: stored.id,
            amount_cents: charged_back,
            total_charged_back_cents: total_charged_back,
        };
        OrderEvent::record(stored.order_id, event).await?;
        tracing::error!(
            order_id = stored.order_id,
            charged_back,
            total_charged_back,
            "Mollie reports a chargeback"
        );
    }

    Ok(())
}
