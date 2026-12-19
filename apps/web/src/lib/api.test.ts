import { describe, expect, it, vi } from 'vitest';
import { api } from './api';

describe('api client', () => {
  it('requests /api/v1/public/directory with encoded filters', async () => {
    const fetchMock = vi.fn().mockResolvedValue({
      ok: true,
      json: async () => [],
    });
    vi.stubGlobal('fetch', fetchMock);

    await api.directory({ domain: 'Visual Arts', q: 'painting' });

    expect(fetchMock).toHaveBeenCalledWith(
      '/api/v1/public/directory?domain=Visual+Arts&q=painting',
      expect.objectContaining({
        credentials: 'include',
        headers: { Accept: 'application/json' },
      }),
    );

    vi.unstubAllGlobals();
  });

  it('throws on non-OK HTTP responses', async () => {
    const fetchMock = vi.fn().mockResolvedValue({
      ok: false,
      status: 503,
    });
    vi.stubGlobal('fetch', fetchMock);

    await expect(api.health()).rejects.toThrow('Request failed (503)');

    vi.unstubAllGlobals();
  });
});
