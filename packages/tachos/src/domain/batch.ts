import type { Assignment } from './assignment';

export type VitalName = 'LCP' | 'INP' | 'CLS' | 'TTFB' | 'FCP';
export type Vitals = Partial<Record<VitalName, number>>;

/** One rule for every arm: a load slower than 10 s counts as 10 s, so one stuck tab cannot swing the mean. */
export const LCP_CAP_MS = 10_000;

const EVENT_NAMES: Record<VitalName, string> = {
  LCP: 'lcp_ms',
  INP: 'inp_ms',
  CLS: 'cls',
  TTFB: 'ttfb_ms',
  FCP: 'fcp_ms',
};
const ORDER: readonly VitalName[] = ['LCP', 'INP', 'CLS', 'TTFB', 'FCP'];

export interface PageViewContext {
  assignment: Assignment;
  pageViewId: string;
  site: string;
}

export interface TrackedEvent {
  event: string;
  value: number;
  metadata: Record<string, string | number>;
}

export interface MeasurementBatch {
  exposure: { flag: string; variant: string; metadata: Record<string, string | number> };
  metrics: TrackedEvent[];
}

export function buildPageViewStart(ctx: PageViewContext): TrackedEvent {
  const { assignment, pageViewId, site } = ctx;
  return {
    event: 'page_view',
    value: 1,
    metadata: { pv: pageViewId, site, flag: assignment.flag, variant: assignment.variant, experiment_id: assignment.experimentId },
  };
}

/** Exposure and measurements travel together, so an arm cannot gain exposures whose measurement was lost. */
export function buildMeasurementBatch(ctx: PageViewContext, vitals: Vitals): MeasurementBatch | null {
  const metadata = { pv: ctx.pageViewId, site: ctx.site, experiment_id: ctx.assignment.experimentId };
  const metrics = ORDER.flatMap((name) => {
    const value = cleanValue(name, vitals[name]);
    return value === null ? [] : [{ event: EVENT_NAMES[name], value, metadata }];
  });
  if (metrics.length === 0) return null;
  return { exposure: { flag: ctx.assignment.flag, variant: ctx.assignment.variant, metadata }, metrics };
}

function cleanValue(name: VitalName, raw: number | undefined): number | null {
  if (raw === undefined || !Number.isFinite(raw) || raw < 0) return null;
  if (name === 'CLS') return Math.round(raw * 1000) / 1000;
  return Math.min(Math.round(raw), LCP_CAP_MS);
}
