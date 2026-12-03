import type { ShippingCountry } from '@/types/country';
import type { AppliedPromotion } from '@/types/shop';

/** The checkout's four amounts in cents; `total = subtotal + shipping - discount`. */
export interface CartTotals {
    subtotal: number;
    shipping: number;
    discount: number;
    total: number;
}

function roundHalfUp(value: number): number {
    const rounded = Math.round(Math.abs(value));
    return rounded === 0 ? 0 : value < 0 ? -rounded : rounded;
}

/**
 * The preview of `support::cart::totals` on the server, to the cent: shipping follows the subtotal
 * before the coupon, the discount's base is subtotal plus shipping, a percentage counts at most 100
 * with halves rounded up, and the discount never exceeds its base.
 */
export function calculateCartTotals(
    subtotal: number,
    promotion: AppliedPromotion | null,
    country: Pick<ShippingCountry, 'shipping_cost_cents' | 'free_shipping_threshold_cents'> | null,
): CartTotals {
    const threshold = country?.free_shipping_threshold_cents ?? null;
    const shipping =
        country === null || subtotal <= 0 || (threshold !== null && subtotal >= threshold)
            ? 0
            : country.shipping_cost_cents;
    const base = subtotal + shipping;
    const discount = promotion === null || base <= 0 ? 0 : discountOf(base, promotion);

    return { subtotal, shipping, discount, total: base - discount };
}

function discountOf(base: number, promotion: AppliedPromotion): number {
    const value = Number(promotion.discount_value);
    const requested =
        promotion.discount_type === 'PERCENTAGE'
            ? roundHalfUp((base * Math.round(Math.min(value, 100) * 100)) / 10_000)
            : roundHalfUp(value);

    return Math.max(0, Math.min(requested, base));
}
