export type PromotionDiscountType = 'PERCENTAGE' | 'FIXED_AMOUNT';

/** A redeemed promotion is locked: only its active state may still change. */
export interface Promotion {
    id: number;
    name: string;
    coupon_code: string;
    discount_type: PromotionDiscountType;
    /** The percentage, or the whole cents of a fixed amount, as a decimal string. */
    discount_value: string;
    starts_at: string | null;
    ends_at: string | null;
    usage_limit_total: number | null;
    usage_limit_per_user: number | null;
    is_active: boolean;
    redemptions_count: number;
}
