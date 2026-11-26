import { flagsmithSink, type EventClient } from './adapters/flagsmith-sink';
import { browserPage, newPageViewId, webVitalsSource } from './adapters/browser';
import { measure } from './application/measure';
import type { Assignment } from './domain/assignment';

export { assignmentOf, type Assignment, type FlagSnapshot } from './domain/assignment';
export { edgeEventsFetch, keepaliveFetch } from './adapters/keepalive-fetch';
export { readVisitorId, writeVisitorId } from './adapters/browser';
export type { EventClient } from './adapters/flagsmith-sink';

export interface StartOptions {
  /** A Flagsmith JS SDK instance initialised with `enableEvents: true` and `fetch: keepaliveFetch`. */
  client: EventClient;
  /** From `assignmentOf(flag, flagsmith.getAllFlags()[flag])`, or from the server for a first view. */
  assignment: Assignment | null;
  identifier: string;
  site: string;
}

/** Measures this page view. Without an assignment (not enrolled, or Flagsmith down) it sends nothing. */
export function startTachos(opts: StartOptions): void {
  if (!opts.assignment) return;
  measure(
    { source: webVitalsSource, page: browserPage(), sink: flagsmithSink(opts.client, opts.identifier) },
    { assignment: opts.assignment, pageViewId: newPageViewId(), site: opts.site },
  );
}
