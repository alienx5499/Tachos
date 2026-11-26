import { shouldMeasure } from '../domain/assignment';
import {
  buildMeasurementBatch,
  buildPageViewStart,
  type MeasurementBatch,
  type PageViewContext,
  type TrackedEvent,
  type VitalName,
  type Vitals,
} from '../domain/batch';

export interface VitalReport {
  name: VitalName;
  value: number;
  navigationType: string;
}

export interface VitalsSource {
  subscribe(onReport: (report: VitalReport) => void): void;
}

export interface PageLifecycle {
  readonly webdriver: boolean;
  onHide(callback: () => void): void;
}

export interface EventSink {
  sendStart(event: TrackedEvent): void;
  sendMeasurement(batch: MeasurementBatch): void;
}

export interface MeasurePorts {
  source: VitalsSource;
  page: PageLifecycle;
  sink: EventSink;
}

/** Wires one page view: page_view now, exposure + vitals together on the first hide. */
export function measure(ports: MeasurePorts, ctx: PageViewContext): void {
  if (!shouldMeasure({ webdriver: ports.page.webdriver, navigationType: 'navigate' })) return;
  ports.sink.sendStart(buildPageViewStart(ctx));

  let latest: Vitals = {};
  let sent = false;
  ports.source.subscribe((report) => {
    if (!shouldMeasure({ webdriver: false, navigationType: report.navigationType })) return;
    latest = { ...latest, [report.name]: report.value };
  });
  ports.page.onHide(() => {
    if (sent) return;
    sent = true;
    const batch = buildMeasurementBatch(ctx, latest);
    if (batch) ports.sink.sendMeasurement(batch);
  });
}
