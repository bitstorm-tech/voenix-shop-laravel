/** The token a plain `fetch` sends; Inertia's router and `useForm` send it on their own. */
export function xsrfToken(): string {
    const cookie = document.cookie.split('; ').find((entry) => entry.startsWith('XSRF-TOKEN='));

    return cookie ? decodeURIComponent(cookie.slice('XSRF-TOKEN='.length)) : '';
}

/**
 * A plain `fetch` with the token. A `419` means the session expired; the rejection sets no new
 * token, so any page visit fetches one and the request is sent once more.
 */
export async function fetchWithXsrf(
    url: string,
    init: Omit<RequestInit, 'headers'> & { headers?: Record<string, string> },
): Promise<Response> {
    const send = () => fetch(url, { ...init, headers: { ...init.headers, 'X-XSRF-TOKEN': xsrfToken() } });
    const response = await send();
    if (response.status !== 419) return response;

    await fetch('/', { method: 'HEAD', cache: 'no-store', signal: init.signal });
    return send();
}
