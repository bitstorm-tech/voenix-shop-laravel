/** The generator answers `402` when the visitor is out of coins; the image generation store names it so. */
export const INSUFFICIENT_MAGIC_COINS_CODE = 'INSUFFICIENT_MAGIC_COINS';

/** What `/magic-coin-request` answers about a signed-in customer's request. */
export type CustomerMagicCoinRequestStatus = 'CAN_REQUEST' | 'PENDING' | 'BLOCKED' | 'COINS_AVAILABLE';
