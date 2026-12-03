/**
 * The contract the two ship surfaces share: the supplier's own job list and the administrator's
 * logistics list, plus the one dialog both of them open.
 */

/** One packing line: what to pack and how many, never a price. */
export interface JobItem {
    article_name: string;
    variant_name: string;
    supplier_article_number: string | null;
    quantity: number;
}

/** What a supplier sees of one of its jobs: no e-mail address, phone, price, or token. */
export interface SupplierJob {
    job_id: number;
    order_id: number;
    /** The Berlin order date the document prints, `yyyy-MM-dd`. */
    order_date: string;
    customer_first_name: string;
    customer_last_name: string;
    shipping_street: string;
    shipping_house_number: string;
    shipping_postal_code: string;
    shipping_city: string;
    shipping_country: string;
    items: JobItem[];
    pdf_available: boolean;
    shipped_at: string | null;
    shipping_carrier: ShippingCarrier | null;
    tracking_number: string | null;
}

/** Everything a supplier sees plus what an operator needs: whose job, which channel, what state. */
export interface AdminJob extends SupplierJob {
    supplier: { id: number; name: string };
    fulfillment_channel: 'SFTP' | 'SPOD';
    generation_attempt_count: number;
    last_generation_error_code: string | null;
    external_reference: string | null;
    remote_state: 'CONFIRMED' | 'NEEDS_ACTION' | 'CANCELLED' | null;
    /** `null` before the first SPOD attempt and on an SFTP job. */
    create_state: 'PENDING' | 'CREATED' | 'OUTCOME_UNKNOWN' | null;
    spod_error_code: string | null;
    shipped_by_user_id: number | null;
    shipped_by_channel: 'SPOD' | null;
    shipping_carrier_reported: string | null;
}

/** The two lists a surface has: what still has to go out, and what already went. */
export type JobStatus = 'OPEN' | 'SHIPPED';

/**
 * The carriers a shipment may be reported with. The list is bounded on purpose: the tracking link
 * of the customer's mail is built on the server from this name, so a client never supplies a URL.
 */
export const SHIPPING_CARRIERS = ['DHL', 'DPD', 'GLS', 'HERMES', 'UPS', 'DEUTSCHE_POST', 'OTHER'] as const;

export type ShippingCarrier = (typeof SHIPPING_CARRIERS)[number];

/** How a carrier is named on screen. The backend prints its own wording in the customer's mail. */
export const SHIPPING_CARRIER_LABELS: Record<ShippingCarrier, string> = {
    DHL: 'DHL',
    DPD: 'DPD',
    GLS: 'GLS',
    HERMES: 'Hermes',
    UPS: 'UPS',
    DEUTSCHE_POST: 'Deutsche Post',
    OTHER: 'Other',
};

/** The order number a supplier sees on screen and on the printed document. */
export function orderNumber(orderId: number): string {
    return `ORD-${orderId}`;
}

/** The job's document; the server answers the PDF, or sends the user back with the reason. */
export function jobDocumentUrl(jobId: number): string {
    return `/production-jobs/${jobId}/document`;
}

export type SpodWebhookState = 'ACTIVE' | 'MISSING' | 'WRONG_URL';

export interface SpodWebhookStatus {
    event_type: string;
    state: SpodWebhookState;
    /** The hosts of this event's subscriptions that miss this deployment; never their paths. */
    other_hosts: string[];
}

export interface SpodWebhookReport {
    subscriptions: SpodWebhookStatus[];
    problem: string | null;
}

/** A SPOD order of a staging destination. */
export interface StagingSpodOrder {
    job_id: number;
    order_id: number;
    spod_order_id: string;
    remote_state: string | null;
    confirmed_at: string | null;
    shipped_at: string | null;
    created_at: string;
}
