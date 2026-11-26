import type { EventSink } from '../application/measure';

type EventOptions = { identifier: string; value: string | number; metadata: Record<string, unknown> };

/** The three Flagsmith JS SDK (>=12.5) calls Tachos needs; the SDK instance satisfies it. */
export interface EventClient {
  trackEvent(event: string, opts: EventOptions): void;
  trackExposureEvent(flag: string, opts: EventOptions): void;
  flushEvents(): Promise<void>;
}

export function flagsmithSink(client: EventClient, identifier: string): EventSink {
  return {
    sendStart(event) {
      client.trackEvent(event.event, { identifier, value: event.value, metadata: event.metadata });
      void client.flushEvents();
    },
    sendMeasurement({ exposure, metrics }) {
      client.trackExposureEvent(exposure.flag, { identifier, value: exposure.variant, metadata: exposure.metadata });
      for (const m of metrics) client.trackEvent(m.event, { identifier, value: m.value, metadata: m.metadata });
      void client.flushEvents();
    },
  };
}
