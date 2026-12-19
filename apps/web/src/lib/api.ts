export type AuthRole = 'creative' | 'coordinator' | 'council';
export type UserRole = 'guest' | AuthRole;

export interface HealthResponse {
  status: string;
  service: string;
  database: string;
}

export interface DomainTaxonomyEntry {
  domain: string;
  subsectors: string[];
}

export interface PublicEvidenceItem {
  id: string;
  kind: string;
  label: string;
  summary: string;
}

export interface PublicCreativeProfile {
  id: string;
  displayName: string;
  domain: string;
  subsector: string;
  practice: string;
  skills: string[];
  generalLocation: string;
  evidence: PublicEvidenceItem[];
  updatedAt: string;
  councilInquiryRoute: string;
}

export interface DirectoryQueryParams {
  domain?: string;
  subsector?: string;
  skill?: string;
  location?: string;
  q?: string;
}

export interface PublicOpportunity {
  id: string;
  title: string;
  kind: string;
  providerName: string;
  description: string;
  eligibility: string;
  cost: string;
  capacity: number;
  deadlineDate: string;
  deliveryLocation: string;
  nextStep: string;
  contactRoute: string;
  state: string;
}

export interface GuidanceTopicEntry {
  id: string;
  label: string;
}

export interface GuidanceItem {
  id: string;
  topic: string;
  title: string;
  summary: string;
  points: string[];
  sourceLabel: string;
  lastReviewed: string;
  nextStepLabel: string | null;
  nextStepPath: string | null;
}

export interface GuidanceResponse {
  disclaimer: string;
  topics: GuidanceTopicEntry[];
  items: GuidanceItem[];
}

export interface AuthUser {
  id: string;
  email: string;
  displayName: string;
  role: AuthRole;
  siteId: string | null;
}

export interface SessionSummary {
  id: string;
  deviceLabel: string | null;
  createdAt: string;
  expiresAt: string;
  isCurrent: boolean;
}

export interface SignupPayload {
  email: string;
  password: string;
  displayName: string;
}

export interface LoginPayload {
  email: string;
  password: string;
  deviceLabel?: string;
}

export interface ClaimAccountPayload {
  token: string;
  email: string;
  password: string;
  displayName?: string;
}

export class ApiClientError extends Error {
  readonly status: number;
  readonly code: string;

  constructor(status: number, code: string, message: string) {
    super(message);
    this.name = 'ApiClientError';
    this.status = status;
    this.code = code;
  }
}

async function parseError(res: Response): Promise<ApiClientError> {
  if (typeof res.json === 'function') {
    try {
      const body: unknown = await res.json();
      if (
        typeof body === 'object' &&
        body !== null &&
        'code' in body &&
        'message' in body &&
        typeof (body as { code: unknown }).code === 'string' &&
        typeof (body as { message: unknown }).message === 'string'
      ) {
        const parsed = body as { code: string; message: string };
        return new ApiClientError(res.status, parsed.code, parsed.message);
      }
    } catch {
      // Fall through to generic HTTP error when body is empty or not JSON.
    }
  }
  return new ApiClientError(res.status, 'http_error', `Request failed (${res.status})`);
}

async function fetchJson<T>(path: string, init?: RequestInit): Promise<T> {
  const headers: Record<string, string> = { Accept: 'application/json' };
  if (init?.body !== undefined) {
    headers['Content-Type'] = 'application/json';
  }
  const res = await fetch(path, {
    ...init,
    credentials: 'include',
    headers: {
      ...headers,
      ...(init?.headers as Record<string, string> | undefined),
    },
  });
  if (!res.ok) {
    throw await parseError(res);
  }
  return (await res.json()) as T;
}

async function fetchVoid(path: string, init?: RequestInit): Promise<void> {
  const headers: Record<string, string> = { Accept: 'application/json' };
  if (init?.body !== undefined) {
    headers['Content-Type'] = 'application/json';
  }
  const res = await fetch(path, {
    ...init,
    credentials: 'include',
    headers: {
      ...headers,
      ...(init?.headers as Record<string, string> | undefined),
    },
  });
  if (!res.ok) {
    throw await parseError(res);
  }
}

export const api = {
  health: () => fetchJson<HealthResponse>('/api/v1/health'),
  taxonomy: () => fetchJson<DomainTaxonomyEntry[]>('/api/v1/taxonomy'),
  directory: (params?: DirectoryQueryParams) => {
    const query = new URLSearchParams();
    if (params?.domain) query.set('domain', params.domain);
    if (params?.subsector) query.set('subsector', params.subsector);
    if (params?.skill) query.set('skill', params.skill);
    if (params?.location) query.set('location', params.location);
    if (params?.q) query.set('q', params.q);
    const qs = query.toString();
    return fetchJson<PublicCreativeProfile[]>(`/api/v1/public/directory${qs ? `?${qs}` : ''}`);
  },
  directoryProfile: (id: string) =>
    fetchJson<PublicCreativeProfile>(`/api/v1/public/directory/${encodeURIComponent(id)}`),
  opportunities: () => fetchJson<PublicOpportunity[]>('/api/v1/public/opportunities'),
  opportunityDetail: (id: string) =>
    fetchJson<PublicOpportunity>(`/api/v1/public/opportunities/${encodeURIComponent(id)}`),
  guidance: () => fetchJson<GuidanceResponse>('/api/v1/public/guidance'),

  signup: (payload: SignupPayload) =>
    fetchJson<AuthUser>('/api/v1/auth/signup', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),

  login: (payload: LoginPayload) =>
    fetchJson<AuthUser>('/api/v1/auth/login', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),

  logout: () =>
    fetchVoid('/api/v1/auth/logout', {
      method: 'POST',
    }),

  me: async (): Promise<AuthUser | null> => {
    const res = await fetch('/api/v1/auth/me', {
      credentials: 'include',
      headers: { Accept: 'application/json' },
    });
    if (res.status === 401) {
      return null;
    }
    if (!res.ok) {
      throw await parseError(res);
    }
    return (await res.json()) as AuthUser;
  },

  sessions: () => fetchJson<SessionSummary[]>('/api/v1/auth/sessions'),

  revokeSession: (id: string) =>
    fetchVoid(`/api/v1/auth/sessions/${encodeURIComponent(id)}`, {
      method: 'DELETE',
    }),

  claimAccount: (payload: ClaimAccountPayload) =>
    fetchJson<AuthUser>('/api/v1/auth/claim', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),
};
