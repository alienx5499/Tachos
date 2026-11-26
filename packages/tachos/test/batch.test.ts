import { describe, expect, it } from 'vitest';
import { buildMeasurementBatch, buildPageViewStart, LCP_CAP_MS } from '../src/domain/batch';

const assignment = { flag: 'ssr_first_screen', variant: 'ssr', experimentId: 7 };
const context = { assignment, pageViewId: 'pv-1', site: 'sortvision.com' };

describe('buildPageViewStart', () => {
  it('carries the variant in metadata so lost measurements can be counted per arm', () => {
    expect(buildPageViewStart(context)).toEqual({
      event: 'page_view',
      value: 1,
      metadata: { pv: 'pv-1', site: 'sortvision.com', flag: 'ssr_first_screen', variant: 'ssr', experiment_id: 7 },
    });
  });
});

describe('buildMeasurementBatch', () => {
  it('puts the exposure first, then one event per vital', () => {
    const batch = buildMeasurementBatch(context, { LCP: 1800.4, CLS: 0.05 });
    expect(batch!.exposure).toEqual({ flag: 'ssr_first_screen', variant: 'ssr', metadata: { pv: 'pv-1', site: 'sortvision.com', experiment_id: 7 } });
    expect(batch!.metrics.map((m) => [m.event, m.value])).toEqual([['lcp_ms', 1800], ['cls', 0.05]]);
  });

  it('caps millisecond vitals at the same limit for every arm', () => {
    const batch = buildMeasurementBatch(context, { LCP: 42_000, INP: 12_000 });
    expect(batch!.metrics.map((m) => m.value)).toEqual([LCP_CAP_MS, LCP_CAP_MS]);
  });

  it('drops values that are not finite or are negative, since the warehouse would score them as 0', () => {
    const batch = buildMeasurementBatch(context, { LCP: Number.NaN, INP: -1, TTFB: Infinity, CLS: 0 });
    expect(batch!.metrics.map((m) => m.event)).toEqual(['cls']);
  });

  it('returns no batch when no vital was measured', () => {
    expect(buildMeasurementBatch(context, {})).toBeNull();
  });
});
