export type MagicCoinRequestStatus = 'PENDING' | 'APPROVED' | 'REJECTED';

/** One refill request with the signals an administrator judges it by. */
export interface MagicCoinRequest {
    id: number;
    status: MagicCoinRequestStatus;
    granted_coins: number | null;
    blocked_user: boolean;
    created_at: string;
    decided_at: string | null;
    decided_by_email: string | null;
    user_id: number;
    user_email: string;
    /** From the shipping address of the profile. */
    user_name: string | null;
    account_created_at: string;
    current_balance: number;
    paid_order_count: number;
    /** Pieces in the active cart. */
    active_cart_item_count: number;
    coins_first_spent_at: string | null;
    coins_last_updated_at: string | null;
    total_request_count: number;
    total_approved_coins: number;
    is_currently_blocked: boolean;
}

export interface MagicCoinRequestBlock {
    id: number;
    user_id: number;
    user_email: string;
    user_name: string | null;
    account_created_at: string;
    current_balance: number;
    paid_order_count: number;
    blocked_at: string;
    blocked_by_email: string | null;
}
