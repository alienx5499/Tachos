import { describe, expect, it, vi } from 'vitest';
import { assignVisitor } from '../src/index';

const opts = { flag: 'f', environmentKey: 'key', api: 'https://flags.example/api/v1/', newId: () => 'new-id' };
const enrolled = { flags: [{ enabled: true, variant: 'ssr', feature: { name: 'f' }, metadata: { experiment: { id: 1, in_experiment: true } } }] };

describe('assignVisitor', () => {
  it('reuses both cookies with no network call', async () => {
    const fetcher = vi.fn();
    const cookie = 'tachos_vid=v1; tachos_assignment=' + encodeURIComponent(JSON.stringify({ flag: 'f', variant: 'ssr', experimentId: 1 }));
    const result = await assignVisitor(new Request('https://site/', { headers: { cookie } }), { ...opts, fetcher });
    expect(fetcher).not.toHaveBeenCalled();
    expect(result).toEqual({ visitorId: 'v1', assignment: { flag: 'f', variant: 'ssr', experimentId: 1 }, setCookies: [] });
  });

  it('asks Flagsmith once for a new visitor and returns cookies to set', async () => {
    const fetcher = vi.fn(async () => Response.json(enrolled));
    const result = await assignVisitor(new Request('https://site/'), { ...opts, fetcher });
    expect(fetcher).toHaveBeenCalledWith('https://flags.example/api/v1/identities/?identifier=new-id', expect.objectContaining({ headers: { 'X-Environment-Key': 'key' } }));
    expect(result.visitorId).toBe('new-id');
    expect(result.assignment?.variant).toBe('ssr');
    expect(result.setCookies).toHaveLength(2);
  });

  it('falls back to control when Flagsmith fails', async () => {
    const fetcher = vi.fn(async () => { throw new Error('down'); });
    const result = await assignVisitor(new Request('https://site/', { headers: { cookie: 'tachos_vid=v2' } }), { ...opts, fetcher });
    expect(result).toEqual({ visitorId: 'v2', assignment: null, setCookies: [] });
  });
});
