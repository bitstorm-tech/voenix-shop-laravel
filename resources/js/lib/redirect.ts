/** Adds the page to return to after signing in, as `?redirect=`. */
export function withRedirect(path: string, redirect: string | null): string {
    return redirect ? `${path}?${new URLSearchParams({ redirect })}` : path;
}
