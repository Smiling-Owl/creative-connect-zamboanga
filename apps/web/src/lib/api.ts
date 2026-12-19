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

async function fetchJson<T>(path: string): Promise<T> {
  const res = await fetch(path, {
    credentials: 'include',
    headers: { Accept: 'application/json' },
  });
  if (!res.ok) {
    throw new Error(`Request failed (${res.status})`);
  }
  return (await res.json()) as T;
}

export const api = {
  health: () => fetchJson<HealthResponse>('/api/v1/health'),
  taxonomy: () => fetchJson<DomainTaxonomyEntry[]>('/api/v1/taxonomy'),
  directory: (params?: { domain?: string; q?: string }) => {
    const query = new URLSearchParams();
    if (params?.domain) query.set('domain', params.domain);
    if (params?.q) query.set('q', params.q);
    const qs = query.toString();
    return fetchJson<PublicCreativeProfile[]>(`/api/v1/public/directory${qs ? `?${qs}` : ''}`);
  },
  opportunities: () => fetchJson<PublicOpportunity[]>('/api/v1/public/opportunities'),
};
