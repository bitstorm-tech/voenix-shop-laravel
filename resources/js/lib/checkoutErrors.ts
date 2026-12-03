/**
 * Every code the checkout and the payment retry refuse with on the `checkout` field, mapped to the
 * sentence the customer reads. A coupon refused in the cart and the same coupon refused while the
 * checkout reserves it read the same. The unshippable country and the missing phone number arrive
 * as errors of their own fields instead.
 */
export const checkoutErrorKeys: Record<string, string> = {
    PROMOTION_INVALID_CODE: 'checkout.errors.promotion.invalidCode',
    PROMOTION_INACTIVE: 'checkout.errors.promotion.inactive',
    PROMOTION_NOT_STARTED: 'checkout.errors.promotion.notStarted',
    PROMOTION_EXPIRED: 'checkout.errors.promotion.expired',
    PROMOTION_TOTAL_EXHAUSTED: 'checkout.errors.promotion.totalExhausted',
    PROMOTION_PER_USER_EXHAUSTED: 'checkout.errors.promotion.perUserExhausted',
    PROMOTION_LOGIN_REQUIRED: 'checkout.errors.promotion.loginRequired',
    CART_EMPTY: 'checkout.errors.cartEmpty',
    CART_ITEM_UNAVAILABLE: 'checkout.errors.itemUnavailable',
    CART_IMAGE_UNAVAILABLE: 'checkout.errors.imageUnavailable',
    CART_TOTAL_TOO_LARGE: 'checkout.errors.totalTooLarge',
    /**
     * The payment was not started. Whether Mollie refused or a race left the order pending, the
     * cart is still there, so trying again is the offer.
     */
    PAYMENT_NOT_STARTED: 'checkout.errors.paymentNotStarted',
    ORDER_ALREADY_PAID: 'checkout.errors.orderAlreadyPaid',
    ORDER_NOT_PAYABLE: 'checkout.errors.orderNotPayable',
};

/** The translation key of a refusal code, or `null` for a code this table does not know. */
export function checkoutErrorKey(code: string | undefined): string | null {
    return code === undefined ? null : (checkoutErrorKeys[code] ?? null);
}
