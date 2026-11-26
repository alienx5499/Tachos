import { describe, expect, it } from 'vitest';
import { measure, type EventSink, type VitalReport } from '../src/application/measure';
import type { MeasurementBatch, TrackedEvent } from '../src/domain/batch';

function harness(webdriver = false) {
  let report: (r: VitalReport) => void = () => {};
  let hide: () => void = () => {};
  const sent = { starts: [] as TrackedEvent[], batches: [] as MeasurementBatch[] };
  const sink: EventSink = {
    sendStart: (e) => void sent.starts.push(e),
    sendMeasurement: (b) => void sent.batches.push(b),
  };
  const ports = {
    source: { subscribe: (cb: (r: VitalReport) => void) => void (report = cb) },
    page: { onHide: (cb: () => void) => void (hide = cb), webdriver },
    sink,
  };
  const ctx = { assignment: { flag: 'f', variant: 'ssr', experimentId: 1 }, pageViewId: 'pv', site: 's' };
  return { ports, ctx, sent, report: (r: VitalReport) => report(r), hide: () => hide() };
}

describe('measure', () => {
  it('sends the page view at once and one measurement batch on the first hide', () => {
    const h = harness();
    measure(h.ports, h.ctx);
    h.report({ name: 'LCP', value: 2000, navigationType: 'navigate' });
    h.report({ name: 'LCP', value: 2100, navigationType: 'navigate' });
    h.hide();
    h.hide();
    expect(h.sent.starts).toHaveLength(1);
    expect(h.sent.batches).toHaveLength(1);
    expect(h.sent.batches[0]?.metrics).toEqual([{ event: 'lcp_ms', value: 2100, metadata: { pv: 'pv', site: 's', experiment_id: 1 } }]);
  });

  it('ignores reports from back/forward-cache restores', () => {
    const h = harness();
    measure(h.ports, h.ctx);
    h.report({ name: 'LCP', value: 300, navigationType: 'back-forward-cache' });
    h.hide();
    expect(h.sent.batches).toHaveLength(0);
  });

  it('sends nothing for automated browsers', () => {
    const h = harness(true);
    measure(h.ports, h.ctx);
    h.report({ name: 'LCP', value: 2000, navigationType: 'navigate' });
    h.hide();
    expect(h.sent).toEqual({ starts: [], batches: [] });
  });
});
