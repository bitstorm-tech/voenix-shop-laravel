/**
 * Sends `image` to the admin's background removal and answers the cut-out; nothing is stored.
 * A plain `fetch`, because Inertia's HTTP client reads every answer as text and would break the bytes.
 */
export async function removeImageBackground(image: Blob): Promise<Blob> {
    const form = new FormData();
    const extension = { 'image/png': 'png', 'image/webp': 'webp' }[image.type] ?? 'jpg';
    form.append('file', image, `image.${extension}`);

    const response = await fetch('/admin/background-removals', {
        method: 'POST',
        body: form,
        headers: { Accept: 'application/json', 'X-XSRF-TOKEN': xsrfToken() },
    });
    if (!response.ok) {
        const answer = (await response.json().catch(() => ({}))) as {
            message?: string;
            errors?: Record<string, string[]>;
        };
        throw new Error(answer.errors?.file?.[0] ?? answer.message ?? 'The background could not be removed.');
    }

    return response.blob();
}

function xsrfToken(): string {
    const cookie = document.cookie.split('; ').find((entry) => entry.startsWith('XSRF-TOKEN='));

    return cookie ? decodeURIComponent(cookie.slice('XSRF-TOKEN='.length)) : '';
}
