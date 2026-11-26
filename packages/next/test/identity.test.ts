import { describe, expect, it } from 'vitest';
import { assignmentFromIdentity, cookieValue, readAssignmentCookie, assignmentCookie } from '../src/domain/identity';

const identity = {
  flags: [
    { enabled: true, feature_state_value: null, feature: { id: 1, name: 'other' } },
    { enabled: true, feature_state_value: null, variant: 'ssr', feature: { id: 2, name: 'ssr_first_screen' }, metadata: { experiment: { id: 9, name: 'e', in_experiment: true } } },
  ],
};

describe('assignmentFromIdentity', () => {
  it('finds the enrolled variant of the named flag', () => {
    expect(assignmentFromIdentity('ssr_first_screen', identity)).toEqual({ flag: 'ssr_first_screen', variant: 'ssr', experimentId: 9 });
  });
  it('returns null when the flag is absent or the body is not an identity', () => {
    expect(assignmentFromIdentity('missing', identity)).toBeNull();
    expect(assignmentFromIdentity('ssr_first_screen', { detail: 'nope' })).toBeNull();
  });
});

describe('cookies', () => {
  it('reads a named cookie from a header', () => {
    expect(cookieValue('a=1; tachos_vid=abc; b=2', 'tachos_vid')).toBe('abc');
    expect(cookieValue(null, 'tachos_vid')).toBeNull();
  });
  it('round-trips an assignment and rejects a tampered one', () => {
    const a = { flag: 'f', variant: 'ssr', experimentId: 3 };
    const header = assignmentCookie(a).split(';')[0]!;
    expect(readAssignmentCookie(header, 'f')).toEqual(a);
    expect(readAssignmentCookie('tachos_assignment=%7B%22flag%22%3A1%7D', 'f')).toBeNull();
    expect(readAssignmentCookie(header, 'another_flag')).toBeNull();
  });
});
