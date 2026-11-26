import { describe, expect, it, vi } from 'vitest';
import { flagsmithSink, type EventClient } from '../src/adapters/flagsmith-sink';
import { edgeEventsFetch, keepaliveFetch } from '../src/adapters/keepalive-fetch';

function fakeClient() {
  const calls: unknown[][] = [];
  const client: EventClient = {
    trackEvent: (...a) => void calls.push(['event', ...a]),
    trackExposureEvent: (...a) => void calls.push(['exposure', ...a]),
    flushEvents: () => (calls.push(['flush']), Promise.resolve()),
  };
  return { client, calls };
}

describe('flagsmithSink', () => {
  it('records the exposure before the metrics and flushes once', () => {
    const { client, calls } = fakeClient();
    const meta = { pv: 'p', site: 's', experiment_id: 1 };
    flagsmithSink(client, 'visitor-1').sendMeasurement({
      exposure: { flag: 'f', variant: 'ssr', metadata: meta },
      metrics: [{ event: 'lcp_ms', value: 1500, metadata: meta }],
    });
    expect(calls).toEqual([
      ['exposure', 'f', { identifier: 'visitor-1', value: 'ssr', metadata: meta }],
      ['event', 'lcp_ms', { identifier: 'visitor-1', value: 1500, metadata: meta }],
      ['flush'],
    ]);
  });

  it('flushes the page view at once so it survives a short visit', () => {
    const { client, calls } = fakeClient();
    flagsmithSink(client, 'v').sendStart({ event: 'page_view', value: 1, metadata: { pv: 'p' } });
    expect(calls.map((c) => c[0])).toEqual(['event', 'flush']);
  });
});

describe('keepaliveFetch', () => {
  it('adds keepalive and keeps the SDK headers', async () => {
    const spy = vi.fn(async () => new Response(null, { status: 202 }));
    vi.stubGlobal('fetch', spy);
    await keepaliveFetch('https://x/api/v1/events', { method: 'POST', headers: { 'X-Environment-Key': 'k' } });
    expect(spy).toHaveBeenCalledWith('https://x/api/v1/events', { method: 'POST', headers: { 'X-Environment-Key': 'k' }, keepalive: true });
    vi.unstubAllGlobals();
  });
});

describe('edgeEventsFetch', () => {
  it('sends events as a preflight-free simple request with the key in the URL', async () => {
    const calls: Array<[string, RequestInit]> = [];
    vi.stubGlobal('fetch', (url: string, init: RequestInit) => {
      calls.push([url, init]);
      return Promise.resolve(new Response(null, { status: 202 }));
    });
    await edgeEventsFetch('https://edge.test/api/v1/events', {
      method: 'POST',
      body: '{"events":[]}',
      headers: { 'X-Environment-Key': 'key 1', 'Content-Type': 'application/json' },
    });
    const [url, init] = calls[0]!;
    expect(url).toBe('https://edge.test/api/v1/events?k=key%201');
    expect(init.headers).toEqual({ 'Content-Type': 'text/plain;charset=UTF-8' });
    expect(init.keepalive).toBe(true);
    expect(init.body).toBe('{"events":[]}');
    vi.unstubAllGlobals();
  });

  it('leaves other SDK calls unchanged apart from keepalive', async () => {
    const calls: Array<[string, RequestInit]> = [];
    vi.stubGlobal('fetch', (url: string, init: RequestInit) => {
      calls.push([url, init]);
      return Promise.resolve(new Response('{}'));
    });
    await edgeEventsFetch('https://edge.test/api/v1/flags/', { headers: { 'X-Environment-Key': 'k' } });
    const [url, init] = calls[0]!;
    expect(url).toBe('https://edge.test/api/v1/flags/');
    expect(init.keepalive).toBe(true);
    vi.unstubAllGlobals();
  });
});
