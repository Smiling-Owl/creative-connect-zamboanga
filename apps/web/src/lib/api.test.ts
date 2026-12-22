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
  it('requests /api/v1/public/directory with encoded filters including subsector, skill, and location', async () => {
    const fetchMock = vi.fn().mockResolvedValue({
      ok: true,
      json: async () => [],
    });
    vi.stubGlobal('fetch', fetchMock);

    await api.directory({
      domain: 'Visual Arts',
      subsector: 'Painting',
      skill: 'oil painting',
      location: 'Area 1',
      q: 'mural',
    });

    expect(fetchMock).toHaveBeenCalledWith(
      '/api/v1/public/directory?domain=Visual+Arts&subsector=Painting&skill=oil+painting&location=Area+1&q=mural',
      expect.objectContaining({
        credentials: 'include',
        headers: { Accept: 'application/json' },
      }),
    );
  });

  it('fetches public creative profile, opportunity detail, and guidance', async () => {
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce({
        ok: true,
        json: async () => ({ id: 'prof-1', displayName: 'Jun Reyes' }),
      })
      .mockResolvedValueOnce({
        ok: true,
        json: async () => ({ id: 'opp-1', title: 'Community Workshop' }),
      })
      .mockResolvedValueOnce({
        ok: true,
        json: async () => ({
          disclaimer: 'Not legal advice.',
          topics: [{ id: 'formalization', label: 'Registration and permits' }],
          items: [],
        }),
      });
    vi.stubGlobal('fetch', fetchMock);

    const profile = await api.directoryProfile('prof-1');
    expect(profile.id).toBe('prof-1');
    expect(fetchMock).toHaveBeenNthCalledWith(
      1,
      '/api/v1/public/directory/prof-1',
      expect.objectContaining({ credentials: 'include' }),
    );

    const opp = await api.opportunityDetail('opp-1');
    expect(opp.id).toBe('opp-1');
    expect(fetchMock).toHaveBeenNthCalledWith(
      2,
      '/api/v1/public/opportunities/opp-1',
      expect.objectContaining({ credentials: 'include' }),
    );

    const guidance = await api.guidance();
    expect(guidance.topics).toEqual([{ id: 'formalization', label: 'Registration and permits' }]);
    expect(fetchMock).toHaveBeenNthCalledWith(
      3,
      '/api/v1/public/guidance',
      expect.objectContaining({ credentials: 'include' }),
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

  it('calls Phase 3 record, visibility, and case endpoints', async () => {
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce({
        ok: true,
        status: 201,
        json: async () => ({ id: 'rec-1', councilReference: 'CCZ-0001' }),
      })
      .mockResolvedValueOnce({
        ok: true,
        status: 200,
        json: async () => ({ record: null, history: [], cases: [] }),
      })
      .mockResolvedValueOnce({
        ok: true,
        status: 200,
        json: async () => ({ id: 'rec-1', optedIn: false }),
      })
      .mockResolvedValueOnce({
        ok: true,
        status: 201,
        json: async () => ({ id: 'case-1', kind: 'withdrawal', state: 'open' }),
      });
    vi.stubGlobal('fetch', fetchMock);

    const created = await api.createRecord({
      displayName: 'Jun Reyes',
      legalName: 'Jun Reyes',
      domain: 'Visual Arts',
      subsector: 'Painting',
      practice: 'Mural painting',
      skills: ['murals'],
      generalLocation: 'Area 1',
      interests: [],
      followupMode: 'own_channel',
      followupChannel: 'jun@demo.invalid',
      evidenceItems: [
        {
          id: 'ev-1',
          kind: 'sample',
          label: 'Barangay mural',
          summary: 'Community mural painted in 2025.',
          approvedForPublic: true,
        },
      ],
      acknowledgedInfoUse: true,
      optedIn: false,
    });
    expect(created.councilReference).toBe('CCZ-0001');
    expect(fetchMock).toHaveBeenNthCalledWith(
      1,
      '/api/v1/records',
      expect.objectContaining({ method: 'POST', credentials: 'include' }),
    );

    const home = await api.myRecord();
    expect(home.record).toBeNull();
    expect(fetchMock).toHaveBeenNthCalledWith(
      2,
      '/api/v1/records/me',
      expect.objectContaining({ credentials: 'include' }),
    );

    await api.setVisibility('rec-1', false);
    expect(fetchMock).toHaveBeenNthCalledWith(
      3,
      '/api/v1/records/rec-1/visibility',
      expect.objectContaining({
        method: 'PATCH',
        body: JSON.stringify({ optedIn: false }),
      }),
    );

    const createdCase = await api.createCase('rec-1', {
      kind: 'withdrawal',
      reason: 'Stepping back from directory.',
    });
    expect(createdCase.id).toBe('case-1');
    expect(fetchMock).toHaveBeenNthCalledWith(
      4,
      '/api/v1/records/rec-1/cases',
      expect.objectContaining({
        method: 'POST',
        body: JSON.stringify({
          kind: 'withdrawal',
          reason: 'Stepping back from directory.',
        }),
      }),
    );
  });

  it('sends Idempotency-Key header and parses 409 version_conflict currentRecord', async () => {
    const serverSnapshot = { id: 'rec-1', version: 3, displayName: 'Mika Updated' };
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce({
        ok: true,
        status: 201,
        json: async () => ({ id: 'rec-1', councilReference: 'CCZ-0009' }),
      })
      .mockResolvedValueOnce({
        ok: false,
        status: 409,
        json: async () => ({
          code: 'version_conflict',
          message: 'This record was updated elsewhere since your offline copy was saved.',
          currentRecord: serverSnapshot,
        }),
      });
    vi.stubGlobal('fetch', fetchMock);

    await api.createRecord(
      {
        displayName: 'Mika Santos',
        legalName: 'Mikaela Santos',
        domain: 'Visual Arts',
        subsector: 'Painting',
        practice: 'Painting',
        skills: ['acrylic'],
        generalLocation: 'Area 1',
        interests: [],
        followupMode: 'coordinator_mediated',
        followupChannel: null,
        evidenceItems: [
          {
            id: 'ev-1',
            kind: 'assisted_description',
            label: 'Sample',
            summary: 'Shown at hub.',
            approvedForPublic: false,
          },
        ],
        acknowledgedInfoUse: true,
        optedIn: false,
      },
      'idem-key-123',
    );

    expect(fetchMock).toHaveBeenNthCalledWith(
      1,
      '/api/v1/records',
      expect.objectContaining({
        method: 'POST',
        headers: expect.objectContaining({
          'Idempotency-Key': 'idem-key-123',
        }),
      }),
    );

    try {
      await api.updateRecord(
        'rec-1',
        {
          baseVersion: 1,
          displayName: 'Mika Local',
          legalName: 'Mikaela Santos',
          domain: 'Visual Arts',
          subsector: 'Painting',
          practice: 'Painting',
          skills: ['acrylic'],
          generalLocation: 'Area 1',
          interests: [],
          followupMode: 'coordinator_mediated',
          followupChannel: null,
          evidenceItems: [],
          acknowledgedInfoUse: true,
        },
        'idem-patch-456',
      );
      expect.unreachable('Expected 409 version_conflict');
    } catch (err) {
      expect(err).toBeInstanceOf(ApiClientError);
      const apiErr = err as ApiClientError;
      expect(apiErr.status).toBe(409);
      expect(apiErr.code).toBe('version_conflict');
      expect(apiErr.currentRecord).toEqual(serverSnapshot);
    }
  });

  it('calls Phase 4 coordinator endpoints', async () => {
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce({ ok: true, json: async () => [] })
      .mockResolvedValueOnce({ ok: true, json: async () => ({ record: { id: 'rec-1' }, history: [], cases: [] }) })
      .mockResolvedValueOnce({ ok: true, status: 201, json: async () => ({ id: 10, action: 'coordinator_followup_note' }) })
      .mockResolvedValueOnce({ ok: true, status: 201, json: async () => ({ token: 'tok-abc', expiresAt: '2026-12-27T00:00:00Z', recordId: 'rec-1', councilReference: 'CCZ-0001' }) });
    vi.stubGlobal('fetch', fetchMock);

    await api.coordinatorRecords({ q: 'Mika', status: 'received' });
    expect(fetchMock).toHaveBeenNthCalledWith(
      1,
      '/api/v1/coordinator/records?q=Mika&status=received',
      expect.objectContaining({ credentials: 'include' }),
    );

    await api.coordinatorRecord('rec-1');
    expect(fetchMock).toHaveBeenNthCalledWith(
      2,
      '/api/v1/coordinator/records/rec-1',
      expect.objectContaining({ credentials: 'include' }),
    );

    await api.addCoordinatorNote('rec-1', 'Called creative at barangay desk.');
    expect(fetchMock).toHaveBeenNthCalledWith(
      3,
      '/api/v1/coordinator/records/rec-1/notes',
      expect.objectContaining({
        method: 'POST',
        body: JSON.stringify({ reason: 'Called creative at barangay desk.' }),
      }),
    );

    const tokenResp = await api.issueClaimToken('rec-1');
    expect(tokenResp.token).toBe('tok-abc');
    expect(fetchMock).toHaveBeenNthCalledWith(
      4,
      '/api/v1/coordinator/records/rec-1/claim-token',
      expect.objectContaining({ method: 'POST' }),
    );
  });

  it('calls Phase 5 council queue, review, duplicate, and case endpoints', async () => {
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce({ ok: true, json: async () => [] })
      .mockResolvedValueOnce({
        ok: true,
        json: async () => ({ record: { id: 'rec-1', internalNotes: '' }, history: [], cases: [], linkedRecords: [] }),
      })
      .mockResolvedValueOnce({ ok: true, json: async () => ({ id: 'rec-1', appState: 'under_review' }) })
      .mockResolvedValueOnce({ ok: true, json: async () => ({ id: 'rec-1', appState: 'verified' }) })
      .mockResolvedValueOnce({ ok: true, json: async () => ({ id: 'rec-1', duplicateFlag: false }) })
      .mockResolvedValueOnce({
        ok: true,
        json: async () => ({ record: { id: 'rec-1', appState: 'under_review' }, history: [], cases: [], linkedRecords: [] }),
      });
    vi.stubGlobal('fetch', fetchMock);

    await api.councilQueue({ filter: 'pending', q: 'Mika' });
    expect(fetchMock).toHaveBeenNthCalledWith(
      1,
      '/api/v1/council/queue?filter=pending&q=Mika',
      expect.objectContaining({ credentials: 'include' }),
    );

    await api.councilRecord('rec-1');
    expect(fetchMock).toHaveBeenNthCalledWith(
      2,
      '/api/v1/council/records/rec-1',
      expect.objectContaining({ credentials: 'include' }),
    );

    await api.startReview('rec-1');
    expect(fetchMock).toHaveBeenNthCalledWith(
      3,
      '/api/v1/council/records/rec-1/start-review',
      expect.objectContaining({ method: 'POST' }),
    );

    await api.approveRecord('rec-1', { approvePublicContent: false, publicChangesReason: 'Remove phone' });
    expect(fetchMock).toHaveBeenNthCalledWith(
      4,
      '/api/v1/council/records/rec-1/approve',
      expect.objectContaining({
        method: 'POST',
        body: JSON.stringify({ approvePublicContent: false, publicChangesReason: 'Remove phone' }),
      }),
    );

    await api.resolveDuplicate('rec-1', { resolution: 'not_duplicate', reason: 'Different artist' });
    expect(fetchMock).toHaveBeenNthCalledWith(
      5,
      '/api/v1/council/records/rec-1/resolve-duplicate',
      expect.objectContaining({
        method: 'POST',
        body: JSON.stringify({ resolution: 'not_duplicate', reason: 'Different artist' }),
      }),
    );

    await api.resolveCase('case-1', { outcome: 'reopen_review', resolutionNote: 'New evidence reviewed' });
    expect(fetchMock).toHaveBeenNthCalledWith(
      6,
      '/api/v1/council/cases/case-1/resolve',
      expect.objectContaining({
        method: 'POST',
        body: JSON.stringify({ outcome: 'reopen_review', resolutionNote: 'New evidence reviewed' }),
      }),
    );
  });

  it('calls Phase 6 opportunity management, referral tracker, and creative referral endpoints', async () => {
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce({ ok: true, json: async () => [] })
      .mockResolvedValueOnce({ ok: true, status: 201, json: async () => ({ id: 'opp-1', state: 'draft' }) })
      .mockResolvedValueOnce({ ok: true, json: async () => ({ id: 'opp-1', state: 'published' }) })
      .mockResolvedValueOnce({ ok: true, status: 201, json: async () => ({ id: 'ref-1', state: 'interest' }) })
      .mockResolvedValueOnce({ ok: true, json: async () => ({ id: 'ref-1', state: 'confirmed' }) })
      .mockResolvedValueOnce({ ok: true, json: async () => ({ id: 'ref-1', state: 'completed' }) })
      .mockResolvedValueOnce({ ok: true, status: 201, json: async () => ({ id: 'case-9', kind: 'outcome_correction' }) });
    vi.stubGlobal('fetch', fetchMock);

    await api.councilOpportunities();
    expect(fetchMock).toHaveBeenNthCalledWith(
      1,
      '/api/v1/council/opportunities',
      expect.objectContaining({ credentials: 'include' }),
    );

    await api.createOpportunity({
      title: 'Weaving Clinic',
      kind: 'Workshop',
      providerName: 'Council Desk',
      description: 'Hands-on weaving session.',
      eligibility: 'Verified creatives',
      cost: 'Free',
      capacity: 15,
      deadlineDate: '2026-12-31',
      deliveryLocation: 'Demo Hub A',
      ownerName: 'Council Office',
      nextStep: 'Express interest online.',
      contactRoute: 'Council desk',
    });
    expect(fetchMock).toHaveBeenNthCalledWith(
      2,
      '/api/v1/council/opportunities',
      expect.objectContaining({ method: 'POST' }),
    );

    await api.publishOpportunity('opp-1');
    expect(fetchMock).toHaveBeenNthCalledWith(
      3,
      '/api/v1/council/opportunities/opp-1/publish',
      expect.objectContaining({ method: 'POST' }),
    );

    await api.expressInterest('opp-1');
    expect(fetchMock).toHaveBeenNthCalledWith(
      4,
      '/api/v1/opportunities/opp-1/interest',
      expect.objectContaining({ method: 'POST' }),
    );

    await api.confirmReferral('ref-1', 'Arrive 15 minutes early at Hub A.');
    expect(fetchMock).toHaveBeenNthCalledWith(
      5,
      '/api/v1/council/referrals/ref-1/confirm',
      expect.objectContaining({
        method: 'POST',
        body: JSON.stringify({ practicalInstructions: 'Arrive 15 minutes early at Hub A.' }),
      }),
    );

    await api.recordReferralOutcome('ref-1', { outcome: 'completed' });
    expect(fetchMock).toHaveBeenNthCalledWith(
      6,
      '/api/v1/council/referrals/ref-1/outcome',
      expect.objectContaining({
        method: 'POST',
        body: JSON.stringify({ outcome: 'completed' }),
      }),
    );

    await api.requestOutcomeCorrection('ref-1', 'Signed the attendance sheet late.');
    expect(fetchMock).toHaveBeenNthCalledWith(
      7,
      '/api/v1/referrals/ref-1/outcome-correction',
      expect.objectContaining({
        method: 'POST',
        body: JSON.stringify({ reason: 'Signed the attendance sheet late.' }),
      }),
    );
  });

  it('fetches Phase 7 council overview and role-scoped notifications', async () => {
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce({
        ok: true,
        json: async () => ({
          windowLabel: 'All received records to date',
          excludesDeviceDraftsNote:
            'Received council records only; coordinator device drafts and unsent queues are excluded.',
        }),
      })
      .mockResolvedValueOnce({
        ok: true,
        json: async () => ({
          disclaimer: 'In-app example — no SMS or email is sent.',
          items: [{ id: 1, summary: 'Application submitted', linkPath: '/me' }],
        }),
      });
    vi.stubGlobal('fetch', fetchMock);

    const overview = await api.councilOverview();
    expect(overview.windowLabel).toBe('All received records to date');
    expect(fetchMock).toHaveBeenNthCalledWith(
      1,
      '/api/v1/council/overview',
      expect.objectContaining({ credentials: 'include' }),
    );

    const notifs = await api.notifications();
    expect(notifs.disclaimer).toBe('In-app example — no SMS or email is sent.');
    expect(notifs.items).toHaveLength(1);
    expect(fetchMock).toHaveBeenNthCalledWith(
      2,
      '/api/v1/notifications',
      expect.objectContaining({ credentials: 'include' }),
    );
  });

  it('calls Milestone 2 evidence upload, presigned URL, and council jobs endpoints', async () => {
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce({
        ok: true,
        status: 201,
        json: async () => ({
          id: 'up-1',
          originalFilename: 'sample.png',
          contentType: 'image/png',
          sizeBytes: 128,
          exifStripped: true,
          approvedForPublic: false,
          createdAt: '2026-12-21T00:00:00Z',
        }),
      })
      .mockResolvedValueOnce({
        ok: true,
        json: async () => ({ url: '/api/v1/uploads/up-1/download', expiresInSeconds: 300 }),
      })
      .mockResolvedValueOnce({
        ok: true,
        json: async () => [
          {
            id: 1,
            kind: 'send_email',
            state: 'succeeded',
            attempts: 1,
            maxAttempts: 5,
            runAfter: '2026-12-21T00:00:00Z',
            lastError: null,
            createdAt: '2026-12-21T00:00:00Z',
            completedAt: '2026-12-21T00:00:01Z',
          },
        ],
      });
    vi.stubGlobal('fetch', fetchMock);

    const file = new File([new Uint8Array([137, 80, 78, 71])], 'sample.png', {
      type: 'image/png',
    });
    const uploaded = await api.uploadEvidence(file, {
      creativeRecordId: 'rec-1',
      approvedForPublic: false,
    });
    expect(uploaded.id).toBe('up-1');
    expect(uploaded.exifStripped).toBe(true);
    const [uploadUrl, uploadInit] = fetchMock.mock.calls[0] as [string, RequestInit];
    expect(uploadUrl).toBe('/api/v1/uploads');
    expect(uploadInit.method).toBe('POST');
    expect(uploadInit.body).toBeInstanceOf(FormData);
    expect((uploadInit.headers as Record<string, string>)['Content-Type']).toBeUndefined();

    const presigned = await api.getUploadUrl('up-1');
    expect(presigned.expiresInSeconds).toBe(300);
    expect(fetchMock).toHaveBeenNthCalledWith(
      2,
      '/api/v1/uploads/up-1/url',
      expect.objectContaining({ credentials: 'include' }),
    );

    const jobs = await api.councilJobs();
    expect(jobs).toHaveLength(1);
    expect(jobs[0].state).toBe('succeeded');
    expect(fetchMock).toHaveBeenNthCalledWith(
      3,
      '/api/v1/council/jobs',
      expect.objectContaining({ credentials: 'include' }),
    );
  });

  it('downloads council CSV text on 200 and throws ApiClientError on 403', async () => {
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce({
        ok: true,
        status: 200,
        text: async () => 'council_reference,display_name\nCCZ-0001,Jun Reyes\n',
      })
      .mockResolvedValueOnce({
        ok: false,
        status: 403,
        json: async () => ({
          code: 'forbidden',
          message: 'This action is not available for your role.',
        }),
      });
    vi.stubGlobal('fetch', fetchMock);

    const csv = await api.downloadCsv(api.exportRecordsUrl);
    expect(csv).toContain('CCZ-0001,Jun Reyes');
    expect(fetchMock).toHaveBeenNthCalledWith(
      1,
      '/api/v1/council/export/records.csv',
      expect.objectContaining({
        credentials: 'include',
        headers: { Accept: 'text/csv, application/json' },
      }),
    );

    await expect(api.downloadCsv(api.exportReferralsUrl)).rejects.toMatchObject({
      name: 'ApiClientError',
      status: 403,
      code: 'forbidden',
    });
  });

  it('calls Milestone 3A Wave 1 council admin, staff invite, and password reset endpoints', async () => {
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce({ ok: true, json: async () => [] })
      .mockResolvedValueOnce({ ok: true, status: 201, json: async () => ({ id: 'site-c', code: 'SITE-C' }) })
      .mockResolvedValueOnce({ ok: true, json: async () => ({ staff: [], pendingInvites: [] }) })
      .mockResolvedValueOnce({ ok: true, status: 201, json: async () => ({ id: 'inv-1', token: 'tok-staff' }) })
      .mockResolvedValueOnce({ ok: true, json: async () => ({ revokedCount: 2 }) })
      .mockResolvedValueOnce({ ok: true, status: 201, json: async () => sampleUser })
      .mockResolvedValueOnce({ ok: true, json: async () => ({ message: 'If an account matches...' }) })
      .mockResolvedValueOnce({ ok: true, json: async () => ({ message: 'Password updated.' }) });
    vi.stubGlobal('fetch', fetchMock);

    await api.councilSites();
    expect(fetchMock).toHaveBeenNthCalledWith(
      1,
      '/api/v1/council/sites',
      expect.objectContaining({ credentials: 'include' }),
    );

    await api.createSite({ code: 'SITE-C', name: 'Demo Site C', kind: 'barangay_hall' });
    expect(fetchMock).toHaveBeenNthCalledWith(
      2,
      '/api/v1/council/sites',
      expect.objectContaining({ method: 'POST' }),
    );

    await api.councilStaff();
    expect(fetchMock).toHaveBeenNthCalledWith(
      3,
      '/api/v1/council/staff',
      expect.objectContaining({ credentials: 'include' }),
    );

    const inv = await api.inviteStaff({
      email: 'coord-c@demo.invalid',
      displayName: 'Demo Coord C',
      role: 'coordinator',
      siteId: 'site-c',
    });
    expect(inv.token).toBe('tok-staff');

    const revoked = await api.revokeStaffSessions('staff-1');
    expect(revoked.revokedCount).toBe(2);
    expect(fetchMock).toHaveBeenNthCalledWith(
      5,
      '/api/v1/council/staff/staff-1/revoke-sessions',
      expect.objectContaining({ method: 'POST' }),
    );

    const accepted = await api.acceptStaffInvite({ token: 'tok-staff', password: 'demo-password-123' });
    expect(accepted.id).toBe(sampleUser.id);
    expect(fetchMock).toHaveBeenNthCalledWith(
      6,
      '/api/v1/auth/accept-staff-invite',
      expect.objectContaining({ method: 'POST' }),
    );

    await api.requestPasswordReset('jun@demo.invalid');
    expect(fetchMock).toHaveBeenNthCalledWith(
      7,
      '/api/v1/auth/password-reset/request',
      expect.objectContaining({
        method: 'POST',
        body: JSON.stringify({ email: 'jun@demo.invalid' }),
      }),
    );

    await api.confirmPasswordReset({ token: 'reset-tok', newPassword: 'new-password-123' });
    expect(fetchMock).toHaveBeenNthCalledWith(
      8,
      '/api/v1/auth/password-reset/confirm',
      expect.objectContaining({
        method: 'POST',
        body: JSON.stringify({ token: 'reset-tok', newPassword: 'new-password-123' }),
      }),
    );
  });

  it('calls Milestone 3A Wave 2 recordUploads and takedownUpload endpoints', async () => {
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce({ ok: true, json: async () => [] })
      .mockResolvedValueOnce({
        ok: true,
        json: async () => ({
          id: 'up-1',
          takenDownAt: '2026-12-21T01:30:00Z',
          reason: 'Contains personal ID',
        }),
      });
    vi.stubGlobal('fetch', fetchMock);

    const list = await api.recordUploads('rec-1');
    expect(list).toEqual([]);
    expect(fetchMock).toHaveBeenNthCalledWith(
      1,
      '/api/v1/records/rec-1/uploads',
      expect.objectContaining({ credentials: 'include' }),
    );

    const takenDown = await api.takedownUpload('up-1', 'Contains personal ID');
    expect(takenDown.reason).toBe('Contains personal ID');
    expect(fetchMock).toHaveBeenNthCalledWith(
      2,
      '/api/v1/council/uploads/up-1/takedown',
      expect.objectContaining({
        method: 'POST',
        body: JSON.stringify({ reason: 'Contains personal ID' }),
      }),
    );
  });

  it('calls Milestone 3C DSAR export, anonymization, and guidance CMS endpoints', async () => {
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce({
        ok: true,
        json: async () => ({
          exportedAt: '2026-12-22T00:00:00Z',
          notice: 'RA 10173 export',
          account: { id: 'u1', email: 'jun@demo.invalid', displayName: 'Jun', role: 'creative', createdAt: '2026-12-20T00:00:00Z' },
          record: null,
          uploads: [],
          referrals: [],
          cases: [],
          auditHistory: [],
        }),
      })
      .mockResolvedValueOnce({
        ok: true,
        json: async () => ({
          id: 'rec-1',
          anonymizedAt: '2026-12-22T00:00:00Z',
          reason: 'Withdrawal processed',
          uploadsDeleted: 1,
          sessionsRevoked: 2,
        }),
      })
      .mockResolvedValueOnce({ ok: true, json: async () => [] })
      .mockResolvedValueOnce({ ok: true, status: 201, json: async () => ({ id: 'g-1', slug: 'new-guide' }) })
      .mockResolvedValueOnce({ ok: true, json: async () => ({ id: 'g-1', isPublished: false }) })
      .mockResolvedValueOnce({ ok: true, status: 204 });
    vi.stubGlobal('fetch', fetchMock);

    const dsar = await api.exportMyData();
    expect(dsar.notice).toBe('RA 10173 export');
    expect(fetchMock).toHaveBeenNthCalledWith(
      1,
      '/api/v1/records/me/export',
      expect.objectContaining({ credentials: 'include' }),
    );

    const anon = await api.anonymizeRecord('rec-1', 'Withdrawal processed');
    expect(anon.uploadsDeleted).toBe(1);
    expect(fetchMock).toHaveBeenNthCalledWith(
      2,
      '/api/v1/council/records/rec-1/anonymize',
      expect.objectContaining({
        method: 'POST',
        body: JSON.stringify({ reason: 'Withdrawal processed' }),
      }),
    );

    await api.councilGuidance();
    expect(fetchMock).toHaveBeenNthCalledWith(
      3,
      '/api/v1/council/guidance',
      expect.objectContaining({ credentials: 'include' }),
    );

    const guidePayload = {
      topic: 'formalization' as const,
      title: 'New guide',
      summary: 'Summary',
      points: ['Point 1'],
      sourceLabel: 'Council note',
      lastReviewed: '2026-12-22',
      isPublished: true,
    };
    const created = await api.createGuidance(guidePayload);
    expect(created.id).toBe('g-1');

    await api.updateGuidance('g-1', { ...guidePayload, isPublished: false });
    expect(fetchMock).toHaveBeenNthCalledWith(
      5,
      '/api/v1/council/guidance/g-1',
      expect.objectContaining({ method: 'PATCH' }),
    );

    await expect(api.deleteGuidance('g-1')).resolves.toBeUndefined();
    expect(fetchMock).toHaveBeenNthCalledWith(
      6,
      '/api/v1/council/guidance/g-1',
      expect.objectContaining({ method: 'DELETE' }),
    );
  });

  it('calls Milestone 3B retryCouncilJob endpoint', async () => {
    const fetchMock = vi.fn().mockResolvedValueOnce({
      ok: true,
      json: async () => ({
        id: 42,
        kind: 'send_email',
        state: 'queued',
        attempts: 0,
        maxAttempts: 5,
        runAfter: '2026-12-22T16:12:00Z',
        lastError: null,
        createdAt: '2026-12-22T16:00:00Z',
        completedAt: null,
      }),
    });
    vi.stubGlobal('fetch', fetchMock);

    const retried = await api.retryCouncilJob(42);
    expect(retried.id).toBe(42);
    expect(retried.state).toBe('queued');
    expect(retried.attempts).toBe(0);
    expect(fetchMock).toHaveBeenCalledWith(
      '/api/v1/council/jobs/42/retry',
      expect.objectContaining({
        method: 'POST',
        credentials: 'include',
      }),
    );
  });

  it('calls Milestone 4 councilSettings and updateCouncilSettings endpoints', async () => {
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce({
        ok: true,
        json: async () => ({
          councilInquiryRoute: 'Council-mediated inquiry (pending official ZCCC contact route)',
          updatedAt: null,
        }),
      })
      .mockResolvedValueOnce({
        ok: true,
        json: async () => ({
          councilInquiryRoute: 'Visit City Hall Creative Desk or email desk@demo.invalid',
          updatedAt: '2026-12-22T17:32:00Z',
        }),
      });
    vi.stubGlobal('fetch', fetchMock);

    const current = await api.councilSettings();
    expect(current.updatedAt).toBeNull();
    expect(fetchMock).toHaveBeenNthCalledWith(
      1,
      '/api/v1/council/settings',
      expect.objectContaining({ credentials: 'include' }),
    );

    const updated = await api.updateCouncilSettings(
      'Visit City Hall Creative Desk or email desk@demo.invalid',
    );
    expect(updated.councilInquiryRoute).toBe(
      'Visit City Hall Creative Desk or email desk@demo.invalid',
    );
    expect(fetchMock).toHaveBeenNthCalledWith(
      2,
      '/api/v1/council/settings',
      expect.objectContaining({
        method: 'PATCH',
        body: JSON.stringify({
          councilInquiryRoute: 'Visit City Hall Creative Desk or email desk@demo.invalid',
        }),
      }),
    );
  });
});
