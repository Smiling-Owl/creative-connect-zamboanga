import { afterEach, describe, expect, it, vi } from 'vitest';
import { api, ApiClientError, type AuthUser, type SessionSummary } from './api';

const sampleUser: AuthUser = {
  id: '00000000-0000-0000-0000-000000000001',
  email: 'jun@demo.invalid',
  displayName: 'Jun Reyes',
  role: 'creative',
  siteId: null,
};

afterEach(() => {
  vi.unstubAllGlobals();
});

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
  });

  it('throws ApiClientError with fallback message on non-JSON error responses', async () => {
    const fetchMock = vi.fn().mockResolvedValue({
      ok: false,
      status: 503,
    });
    vi.stubGlobal('fetch', fetchMock);

    await expect(api.health()).rejects.toMatchObject({
      name: 'ApiClientError',
      status: 503,
      code: 'http_error',
      message: 'Request failed (503)',
    });
  });

  it('parses { code, message } JSON error responses into ApiClientError', async () => {
    const fetchMock = vi.fn().mockResolvedValue({
      ok: false,
      status: 409,
      json: async () => ({
        code: 'conflict',
        message: 'An account with this email already exists.',
      }),
    });
    vi.stubGlobal('fetch', fetchMock);

    try {
      await api.signup({
        email: 'jun@demo.invalid',
        password: 'demo-password-123',
        displayName: 'Jun Reyes',
      });
      expect.unreachable('Expected signup to throw ApiClientError');
    } catch (err) {
      expect(err).toBeInstanceOf(ApiClientError);
      const apiErr = err as ApiClientError;
      expect(apiErr.status).toBe(409);
      expect(apiErr.code).toBe('conflict');
      expect(apiErr.message).toBe('An account with this email already exists.');
    }
  });

  it('posts signup payload to /api/v1/auth/signup', async () => {
    const fetchMock = vi.fn().mockResolvedValue({
      ok: true,
      status: 201,
      json: async () => sampleUser,
    });
    vi.stubGlobal('fetch', fetchMock);

    const user = await api.signup({
      email: 'jun@demo.invalid',
      password: 'demo-password-123',
      displayName: 'Jun Reyes',
    });

    expect(user).toEqual(sampleUser);
    expect(fetchMock).toHaveBeenCalledWith(
      '/api/v1/auth/signup',
      expect.objectContaining({
        method: 'POST',
        credentials: 'include',
        headers: {
          Accept: 'application/json',
          'Content-Type': 'application/json',
        },
        body: JSON.stringify({
          email: 'jun@demo.invalid',
          password: 'demo-password-123',
          displayName: 'Jun Reyes',
        }),
      }),
    );
  });

  it('posts login payload to /api/v1/auth/login', async () => {
    const fetchMock = vi.fn().mockResolvedValue({
      ok: true,
      status: 200,
      json: async () => sampleUser,
    });
    vi.stubGlobal('fetch', fetchMock);

    const user = await api.login({
      email: 'jun@demo.invalid',
      password: 'demo-password-123',
      deviceLabel: 'Barangay Hall Desk',
    });

    expect(user).toEqual(sampleUser);
    expect(fetchMock).toHaveBeenCalledWith(
      '/api/v1/auth/login',
      expect.objectContaining({
        method: 'POST',
        credentials: 'include',
        body: JSON.stringify({
          email: 'jun@demo.invalid',
          password: 'demo-password-123',
          deviceLabel: 'Barangay Hall Desk',
        }),
      }),
    );
  });

  it('posts to /api/v1/auth/logout and resolves void on 204', async () => {
    const fetchMock = vi.fn().mockResolvedValue({
      ok: true,
      status: 204,
    });
    vi.stubGlobal('fetch', fetchMock);

    await expect(api.logout()).resolves.toBeUndefined();
    expect(fetchMock).toHaveBeenCalledWith(
      '/api/v1/auth/logout',
      expect.objectContaining({
        method: 'POST',
        credentials: 'include',
      }),
    );
  });

  it('returns null from me() on 401 and returns AuthUser on 200', async () => {
    const unauthorizedMock = vi.fn().mockResolvedValue({
      ok: false,
      status: 401,
      json: async () => ({ code: 'unauthorized', message: 'Sign in to continue.' }),
    });
    vi.stubGlobal('fetch', unauthorizedMock);
    await expect(api.me()).resolves.toBeNull();

    const okMock = vi.fn().mockResolvedValue({
      ok: true,
      status: 200,
      json: async () => sampleUser,
    });
    vi.stubGlobal('fetch', okMock);
    await expect(api.me()).resolves.toEqual(sampleUser);
  });

  it('throws ApiClientError from me() on non-401 server errors', async () => {
    const fetchMock = vi.fn().mockResolvedValue({
      ok: false,
      status: 500,
      json: async () => ({ code: 'internal_error', message: 'Database unavailable.' }),
    });
    vi.stubGlobal('fetch', fetchMock);

    await expect(api.me()).rejects.toMatchObject({
      status: 500,
      code: 'internal_error',
      message: 'Database unavailable.',
    });
  });

  it('fetches active sessions and revokes a session by id', async () => {
    const sessionList: SessionSummary[] = [
      {
        id: 'sess-1',
        deviceLabel: 'Personal phone',
        createdAt: '2026-12-20T01:00:00Z',
        expiresAt: '2026-12-27T01:00:00Z',
        isCurrent: true,
      },
    ];
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce({
        ok: true,
        status: 200,
        json: async () => sessionList,
      })
      .mockResolvedValueOnce({
        ok: true,
        status: 204,
      });
    vi.stubGlobal('fetch', fetchMock);

    const sessions = await api.sessions();
    expect(sessions).toEqual(sessionList);

    await api.revokeSession('sess-1');
    expect(fetchMock).toHaveBeenNthCalledWith(
      2,
      '/api/v1/auth/sessions/sess-1',
      expect.objectContaining({
        method: 'DELETE',
        credentials: 'include',
      }),
    );
  });

  it('posts claimAccount payload to /api/v1/auth/claim', async () => {
    const fetchMock = vi.fn().mockResolvedValue({
      ok: true,
      status: 200,
      json: async () => sampleUser,
    });
    vi.stubGlobal('fetch', fetchMock);

    const user = await api.claimAccount({
      token: 'demo-claim-token',
      email: 'mika@demo.invalid',
      password: 'demo-password-123',
      displayName: 'Mika Santos',
    });

    expect(user).toEqual(sampleUser);
    expect(fetchMock).toHaveBeenCalledWith(
      '/api/v1/auth/claim',
      expect.objectContaining({
        method: 'POST',
        credentials: 'include',
        body: JSON.stringify({
          token: 'demo-claim-token',
          email: 'mika@demo.invalid',
          password: 'demo-password-123',
          displayName: 'Mika Santos',
        }),
      }),
    );
  });
});
