/** The kinds of finding the operations scan records. */
export type FindingKind =
    | 'PAYMENT_UNRESOLVED'
    | 'PAYMENT_PAID_ORDER_UNPAID'
    | 'PAYMENT_CHARGEBACK'
    | 'PRODUCTION_REQUEST_STALLED'
    | 'JOB_GENERATION_STALLED'
    | 'JOB_WITHOUT_DESTINATION'
    | 'DELIVERY_STALLED'
    | 'SPOD_SUBMISSION_STALLED'
    | 'SPOD_QUARANTINED'
    | 'SPOD_REMOTE_ATTENTION'
    | 'SHIPMENT_OVERDUE'
    | 'SUPPLIER_WITHOUT_DESTINATION'
    | 'EMAIL_STALLED'
    | 'EMAIL_FAILED_PERMANENTLY';

/**
 * A row of the pipeline that stands still (or a supplier without an enabled destination), the order
 * it belongs to, and since when. `resolved_at` is set in the resolved list only.
 */
export interface OperationsFinding {
    id: number;
    kind: FindingKind;
    subject_type: 'PAYMENT' | 'REQUEST' | 'JOB' | 'DELIVERY' | 'SUPPLIER' | 'EMAIL';
    subject_id: number;
    order_id: number | null;
    since: string;
    attempt_count: number | null;
    last_error_code: string | null;
    first_seen_at: string;
    alerted_at: string | null;
    resolved_at: string | null;
}
