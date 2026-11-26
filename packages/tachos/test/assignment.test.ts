import { describe, expect, it } from 'vitest';
import { assignmentOf, shouldMeasure } from '../src/domain/assignment';

describe('assignmentOf', () => {
  const enrolled = { enabled: true, value: null, variant: 'ssr', experiment: { id: 3, name: 'x', inExperiment: true } };

  it('returns the variant and experiment for an enrolled identity', () => {
    expect(assignmentOf('f', enrolled)).toEqual({ flag: 'f', variant: 'ssr', experimentId: 3 });
  });

  it.each([
    ['missing flag', null],
    ['disabled flag', { ...enrolled, enabled: false }],
    ['not enrolled', { ...enrolled, experiment: { id: 3, name: 'x', inExperiment: false } }],
    ['no experiment', { enabled: true, value: null }],
    ['no variant', { ...enrolled, variant: undefined }],
  ])('returns null for %s', (_label, flag) => {
    expect(assignmentOf('f', flag)).toBeNull();
  });
});

describe('shouldMeasure', () => {
  it('measures a normal visit', () => {
    expect(shouldMeasure({ webdriver: false, navigationType: 'navigate' })).toBe(true);
  });

  it.each([
    [{ webdriver: true, navigationType: 'navigate' }],
    [{ webdriver: false, navigationType: 'back-forward-cache' }],
  ])('skips automated or restored views %o', (env) => {
    expect(shouldMeasure(env)).toBe(false);
  });
});
