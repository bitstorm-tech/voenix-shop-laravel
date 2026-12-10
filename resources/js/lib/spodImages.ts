import { type ImageWidth, publicImageUrl } from '@/lib/images';

export const spodListingImageUrl = (filename: string, width: ImageWidth) =>
    publicImageUrl(`spod-listing-images/${filename}`, width);
export const spodMockupImageUrl = (filename: string, width: ImageWidth) =>
    publicImageUrl(`spod-mockups/${filename}`, width);
export const spodSizeChartImageUrl = (filename: string, width: ImageWidth) =>
    publicImageUrl(`spod-size-charts/${filename}`, width);

/**
 * The order a shop lists clothing sizes in. The partner sends sizes in no useful order. A size this
 * table does not know, such as "110/116", keeps its order, after the known ones.
 */
const SIZE_RANK: Record<string, number> = {
    XXS: 0,
    XS: 1,
    S: 2,
    M: 3,
    L: 4,
    XL: 5,
    XXL: 6,
    '2XL': 6,
    XXXL: 7,
    '3XL': 7,
    '4XL': 8,
    '5XL': 9,
};

export function sizeRank(size: string): number {
    return SIZE_RANK[size.trim().toUpperCase()] ?? Number.MAX_SAFE_INTEGER;
}

/** A stable sort: two unknown sizes keep the order they arrived in. */
export function sortSizes(sizes: readonly string[]): string[] {
    return [...sizes].sort((a, b) => sizeRank(a) - sizeRank(b));
}

/** "S – 5XL" for several sizes, `null` for one or none: a single size is no choice worth naming. */
export function sizeRange(sizes: readonly string[]): string | null {
    const sorted = sortSizes(sizes);
    if (sorted.length < 2) return null;
    return `${sorted[0]} – ${sorted[sorted.length - 1]}`;
}
