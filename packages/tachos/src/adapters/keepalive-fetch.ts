/**
 * Pass as `fetch` to `flagsmith.init`. The events endpoint needs the X-Environment-Key header,
 * which sendBeacon cannot send; a keepalive fetch can, and outlives the page.
 */
export const keepaliveFetch = (url: string, init?: RequestInit): Promise<Response> =>
  fetch(url, { ...init, keepalive: true });

/**
 * Use behind the Tachos edge (deploy/edge/nginx.conf). Experiment events go out as a CORS simple
 * request: text/plain body and the public client key in `?k=`, with no custom header. Browsers send
 * that without a preflight, so phones and in-app browsers deliver it even while the page closes.
 * The edge puts the header and JSON content type back. Other SDK calls use keepaliveFetch.
 */
export const edgeEventsFetch = (url: string, init: RequestInit = {}): Promise<Response> => {
  if (!/\/events\/?$/.test(new URL(url).pathname)) return keepaliveFetch(url, init);
  const key = new Headers(init.headers).get('X-Environment-Key') ?? '';
  return fetch(`${url}?k=${encodeURIComponent(key)}`, {
    method: 'POST',
    body: init.body ?? null,
    keepalive: true,
    headers: { 'Content-Type': 'text/plain;charset=UTF-8' },
  });
};
