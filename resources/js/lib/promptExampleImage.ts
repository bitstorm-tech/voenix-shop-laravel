/** Served from the public disk as uploaded; there are no resized variants. */
export function promptExampleImageUrl(filename: string): string {
    return `/storage/prompt-example-images/${filename}`;
}
