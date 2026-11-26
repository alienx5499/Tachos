import { assignmentOf, type Assignment } from 'tachos';

interface IdentityFlag {
  enabled: boolean;
  variant?: string;
  feature: { name: string };
  metadata?: { experiment?: { id: number; in_experiment: boolean } };
}

const VISITOR = 'tachos_vid';
const ASSIGNMENT = 'tachos_assignment';
const YEAR = 31_536_000;
const DAY = 86_400;

/** Maps the Flagsmith identities endpoint body to an assignment; anything unexpected means control. */
export function assignmentFromIdentity(flag: string, body: unknown): Assignment | null {
  const flags = (body as { flags?: IdentityFlag[] } | null)?.flags;
  if (!Array.isArray(flags)) return null;
  const found = flags.find((f) => f.feature?.name === flag);
  if (!found) return null;
  const experiment = found.metadata?.experiment;
  return assignmentOf(flag, {
    enabled: found.enabled,
    variant: found.variant,
    experiment: experiment && { id: experiment.id, inExperiment: experiment.in_experiment },
  });
}

export function cookieValue(header: string | null, name: string): string | null {
  const match = header?.match(new RegExp(`(?:^|; )${name}=([^;]+)`));
  return match?.[1] ?? null;
}

export function readAssignmentCookie(header: string | null, flag: string): Assignment | null {
  const raw = cookieValue(header, ASSIGNMENT);
  if (!raw) return null;
  try {
    const a = JSON.parse(decodeURIComponent(raw)) as Partial<Assignment>;
    const valid = a.flag === flag && typeof a.variant === 'string' && Number.isInteger(a.experimentId);
    return valid ? (a as Assignment) : null;
  } catch {
    return null;
  }
}

export const readVisitorCookie = (header: string | null): string | null => cookieValue(header, VISITOR);

export const visitorCookie = (id: string): string => `${VISITOR}=${id}; Max-Age=${YEAR}; Path=/; SameSite=Lax; Secure`;

export const assignmentCookie = (a: Assignment): string =>
  `${ASSIGNMENT}=${encodeURIComponent(JSON.stringify(a))}; Max-Age=${DAY}; Path=/; SameSite=Lax; Secure`;
