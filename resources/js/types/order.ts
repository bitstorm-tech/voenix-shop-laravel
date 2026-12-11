import type { OperationsFinding } from '@/types/operations';
import type { ShopArticleType } from '@/types/shop';

/** The shop's own order lifecycle: `CANCELLED` with two L, and there is no `SHIPPED`. */
export type OrderStatus = 'PENDING' | 'PAID' | 'CANCELLED';

/** Mollie's vocabulary, uppercased: `CANCELED` with one L. It must stay a word of its own. */
export type OrderPaymentStatus = 'OPEN' | 'PENDING' | 'AUTHORIZED' | 'PAID' | 'FAILED' | 'CANCELED' | 'EXPIRED';

/** Shipping progress of a paid order; `null` before production is requested. */
export type OrderShippingStatus = 'OPEN' | 'PARTIALLY_SHIPPED' | 'SHIPPED';

export interface OrderShipment {
    shipped_at: string;
    carrier_name: string | null;
    tracking_number: string | null;
    tracking_url: string | null;
}

/** One ordered line, priced as it was bought; the names are snapshots. */
export interface OrderItem {
    order_item_id: number;
    article_id: number;
    variant_id: number;
    article_type: ShopArticleType;
    article_name: string;
    variant_name: string;
    quantity: number;
    price: number;
    prompt_price: number;
    image_id: number;
}

/**
 * Every order read answers this shape. All amounts are cents and
 * `total = subtotal + shipping_cost - discount_amount`; `payment_status` is `null` for an order
 * that never had a payment.
 */
export interface Order {
    order_id: number;
    created_at: string;
    status: OrderStatus;
    payment_status: OrderPaymentStatus | null;
    shipping_status: OrderShippingStatus | null;
    shipments: OrderShipment[];
    subtotal: number;
    shipping_cost: number;
    discount_amount: number;
    total: number;
    items: OrderItem[];
}

/** One row of the admin order list; `total` is in cents. */
export interface AdminOrderRow {
    order_id: number;
    created_at: string;
    status: OrderStatus;
    payment_status: OrderPaymentStatus | null;
    shipping_status: OrderShippingStatus | null;
    total: number;
    email: string;
    open_findings: number;
}

/** A postal address as the order stored it. */
export interface AdminOrderAddress {
    first_name: string;
    last_name: string;
    street: string;
    house_number: string;
    postal_code: string;
    city: string;
    country: string;
}

/**
 * Who moved an order: the shop itself, the customer, a signed-in admin or supplier, or a
 * fulfillment channel. `actor_id` is the user of an `ADMIN` or `SUPPLIER` event.
 */
export type OrderEventActorType = 'SYSTEM' | 'CUSTOMER' | 'ADMIN' | 'SUPPLIER' | 'CHANNEL';

/** One entry of the order history; `details` holds a few bounded values of the event. */
export interface OrderEvent {
    id: number;
    occurred_at: string;
    kind: string;
    actor_type: OrderEventActorType;
    actor_id: number | null;
    cause: string | null;
    details: Record<string, string | number | null> | null;
    /** The admin's reason for a manual status change; `null` on every other event. */
    note: string | null;
}

export interface TimelineDelivery {
    id: number;
    production_destination_id: number;
    attempt_count: number;
    last_error_code: string | null;
    delivered_at: string | null;
}

export interface TimelineSpodOrder {
    external_reference: string | null;
    create_state: string;
    create_ambiguous_count: number;
    attempt_count: number;
    last_error_code: string | null;
    confirmed_at: string | null;
    remote_state: string | null;
}

export interface TimelineJob {
    id: number;
    supplier_id: number;
    fulfillment_channel: 'SFTP' | 'SPOD';
    generation_attempt_count: number;
    last_generation_error_code: string | null;
    generated_at: string | null;
    prepared_at: string | null;
    shipped_at: string | null;
    shipped_by_user_id: number | null;
    shipped_by_channel: string | null;
    shipping_carrier: string | null;
    tracking_number: string | null;
    production_deliveries: TimelineDelivery[];
    /** The partner order of a SPOD job; `null` on an SFTP job and before the first attempt. */
    production_spod_order: TimelineSpodOrder | null;
}

/**
 * Everything known about one order: the order with its contact data, lines and every payment
 * attempt, the production request and jobs, the order history, and the open findings. Amounts are
 * cents.
 */
export interface OrderTimeline {
    order: {
        id: number;
        cart_id: number;
        promotion_id: number | null;
        status: OrderStatus;
        email: string;
        phone: string | null;
        shipping_address: AdminOrderAddress;
        billing_address: AdminOrderAddress;
        subtotal_cents: number;
        shipping_cost_cents: number;
        discount_cents: number;
        total_cents: number;
        created_at: string;
        updated_at: string;
        order_items: {
            id: number;
            article_name: string;
            variant_name: string;
            quantity: number;
            price_cents: number;
            prompt_price_cents: number;
        }[];
        payments: {
            id: number;
            mollie_payment_id: string;
            status: OrderPaymentStatus;
            amount_cents: number;
            created_at: string;
            updated_at: string;
        }[];
    };
    payment_status: OrderPaymentStatus | null;
    /** `null` until the order is paid. */
    production_request: {
        id: number;
        attempt_count: number;
        last_error_code: string | null;
        created_at: string;
        processed_at: string | null;
        /** Set when the order was cancelled: every production stage skips the request. */
        cancelled_at: string | null;
    } | null;
    production_jobs: TimelineJob[];
    events: OrderEvent[];
    mails: OutboxMail[];
    findings: OperationsFinding[];
}

/** A mail about the order, sent from the outbox; its content is never shown. */
export interface OutboxMail {
    id: number;
    kind: string;
    /** Comma-separated addresses. */
    recipients: string;
    created_at: string;
    sent_at: string | null;
    attempt_count: number;
    next_attempt_at: string | null;
    failed_permanently_at: string | null;
    last_error_code: string | null;
}
