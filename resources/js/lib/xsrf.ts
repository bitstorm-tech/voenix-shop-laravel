/** The token a plain `fetch` sends; Inertia's router and `useForm` send it on their own. */
export function xsrfToken(): string {
    const cookie = document.cookie.split('; ').find((entry) => entry.startsWith('XSRF-TOKEN='));

    return cookie ? decodeURIComponent(cookie.slice('XSRF-TOKEN='.length)) : '';
}

/** A plain `fetch` with the token. */
export function fetchWithXsrf(
    url: string,
    init: Omit<RequestInit, 'headers'> & { headers?: Record<string, string> },
): Promise<Response> {
    return fetch(url, { ...init, headers: { ...init.headers, 'X-XSRF-TOKEN': xsrfToken() } });
}
