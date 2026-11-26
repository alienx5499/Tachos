export type Fetcher = (url: string, init: RequestInit) => Promise<Response>;

/** One identity read with a short timeout; returns null on any failure so the page renders control. */
export async function fetchIdentity(fetcher: Fetcher, api: string, environmentKey: string, visitorId: string, timeoutMs: number): Promise<unknown> {
  try {
    const res = await fetcher(`${api}identities/?identifier=${encodeURIComponent(visitorId)}`, {
      headers: { 'X-Environment-Key': environmentKey },
      signal: AbortSignal.timeout(timeoutMs),
    });
    return res.ok ? await res.json() : null;
  } catch {
    return null;
  }
}
