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
