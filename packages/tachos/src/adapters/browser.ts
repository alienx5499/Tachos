import { onCLS, onFCP, onINP, onLCP, onTTFB, type Metric } from 'web-vitals';
import type { PageLifecycle, VitalReport, VitalsSource } from '../application/measure';

export const webVitalsSource: VitalsSource = {
  subscribe(onReport) {
    const report = (m: Metric): void => onReport({ name: m.name, value: m.value, navigationType: m.navigationType } as VitalReport);
    for (const on of [onLCP, onINP, onCLS, onTTFB, onFCP]) on(report);
  },
};

/**
 * Hidden, not pagehide: Chrome fires pagehide before visibilitychange on unload, and web-vitals
 * reports the final LCP from its own visibilitychange handler. A bubble-phase window listener runs
 * after that handler, so the batch carries the final values.
 */
export function browserPage(): PageLifecycle {
  return {
    webdriver: navigator.webdriver === true,
    onHide(callback) {
      addEventListener('visibilitychange', () => document.visibilityState === 'hidden' && callback());
    },
  };
}

const VISITOR_COOKIE = 'tachos_vid';

export function readVisitorId(): string | null {
  const match = document.cookie.match(/(?:^|; )tachos_vid=([^;]+)/);
  return match?.[1] ?? null;
}

export function writeVisitorId(id: string): void {
  document.cookie = `${VISITOR_COOKIE}=${id}; Max-Age=31536000; Path=/; SameSite=Lax; Secure`;
}

export const newPageViewId = (): string => crypto.randomUUID();
