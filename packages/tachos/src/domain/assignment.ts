/** The subset of a Flagsmith flag that decides whether a visitor is in the experiment. */
export interface FlagSnapshot {
  enabled: boolean;
  variant?: string | undefined;
  experiment?: { id: number; inExperiment: boolean } | undefined;
}

export interface Assignment {
  flag: string;
  variant: string;
  experimentId: number;
}

/** Only an enrolled identity gets an assignment, matching what Flagsmith records as an exposure. */
export function assignmentOf(flag: string, snapshot: FlagSnapshot | null): Assignment | null {
  if (!snapshot?.enabled) return null;
  if (!snapshot.experiment?.inExperiment) return null;
  if (!snapshot.variant) return null;
  return { flag, variant: snapshot.variant, experimentId: snapshot.experiment.id };
}

export interface VisitEnvironment {
  webdriver: boolean;
  navigationType: string;
}

/** Bots and back/forward-cache restores are not page loads, so they would skew both arms. */
export function shouldMeasure(env: VisitEnvironment): boolean {
  if (env.webdriver) return false;
  return env.navigationType !== 'back-forward-cache';
}
