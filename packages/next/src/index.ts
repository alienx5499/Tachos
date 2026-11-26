import type { Assignment } from 'tachos';
import { fetchIdentity, type Fetcher } from './adapters/flagsmith-identity';
import { assignmentCookie, assignmentFromIdentity, readAssignmentCookie, readVisitorCookie, visitorCookie } from './domain/identity';

export interface AssignOptions {
  flag: string;
  /** Client-side environment key of the self-hosted instance. */
  environmentKey: string;
  /** Flagsmith API base, ending in `/api/v1/`. */
  api: string;
  timeoutMs?: number;
  fetcher?: Fetcher;
  newId?: () => string;
}

export interface VisitorAssignment {
  visitorId: string;
  assignment: Assignment | null;
  /** Set-Cookie values the middleware should append to its response. */
  setCookies: string[];
}

/** For Next.js middleware: decides the variant before the page renders. */
export async function assignVisitor(request: Request, opts: AssignOptions): Promise<VisitorAssignment> {
  const header = request.headers.get('cookie');
  const known = readVisitorCookie(header);
  const visitorId = known ?? (opts.newId ?? (() => crypto.randomUUID()))();
  const cached = known ? readAssignmentCookie(header, opts.flag) : null;
  if (cached) return { visitorId, assignment: cached, setCookies: [] };

  const body = await fetchIdentity(opts.fetcher ?? fetch, opts.api, opts.environmentKey, visitorId, opts.timeoutMs ?? 800);
  const assignment = assignmentFromIdentity(opts.flag, body);
  const setCookies = [
    ...(known ? [] : [visitorCookie(visitorId)]),
    ...(assignment ? [assignmentCookie(assignment)] : []),
  ];
  return { visitorId, assignment, setCookies };
}

export { readAssignmentCookie } from './domain/identity';
