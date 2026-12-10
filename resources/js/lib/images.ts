/** The widths the image routes serve; any other is answered in 400. */
export type ImageWidth = 80 | 200 | 400 | 1000 | 1600;

/** A public image, `path` below the public disk, scaled to `width`. */
export function publicImageUrl(path: string, width: ImageWidth): string {
    return `/api/images/${width}/${path}`;
}

/** A customer's print image, for its owner only. */
export function printImageUrl(id: number, width: ImageWidth): string {
    return `/print-images/${width}/${id}`;
}

/** Any stored print image by its file name, for admins only. */
export function adminPrintImageUrl(filename: string, width: ImageWidth): string {
    return `/admin/print-images/${width}/${filename}`;
}
