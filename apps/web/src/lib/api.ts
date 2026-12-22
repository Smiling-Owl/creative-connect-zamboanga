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

export type EvidenceKind = 'link' | 'sample' | 'assisted_description';
export type FollowupMode = 'own_channel' | 'coordinator_mediated';
export type AppState =
  | 'received'
  | 'under_review'
  | 'changes_requested'
  | 'verified'
  | 'declined';
export type PublicReviewState = 'not_submitted' | 'pending' | 'approved' | 'changes_needed';
export type CaseKind =
  | 'human_review'
  | 'outcome_correction'
  | 'profile_correction'
  | 'withdrawal';

export interface EvidenceItem {
  id: string;
  kind: EvidenceKind;
  label: string;
  summary: string;
  approvedForPublic: boolean;
}

export interface IntakePayload {
  displayName: string;
  legalName: string;
  domain: string;
  subsector: string;
  practice: string;
  skills: string[];
  generalLocation: string;
  interests: string[];
  followupMode: FollowupMode;
  followupChannel?: string | null;
  evidenceItems: EvidenceItem[];
  acknowledgedInfoUse: boolean;
  optedIn: boolean;
}

export interface UpdateRecordPayload {
  baseVersion?: number;
  displayName: string;
  legalName: string;
  domain: string;
  subsector: string;
  practice: string;
  skills: string[];
  generalLocation: string;
  interests: string[];
  followupMode: FollowupMode;
  followupChannel?: string | null;
  evidenceItems: EvidenceItem[];
  acknowledgedInfoUse: boolean;
  optedIn?: boolean;
}

export interface CreativeRecordDetail {
  id: string;
  userId: string | null;
  councilReference: string | null;
  displayName: string;
  legalName: string;
  domain: string;
  subsector: string;
  practice: string;
  skills: string[];
  generalLocation: string;
  interests: string[];
  followupMode: FollowupMode;
  followupChannel: string | null;
  followupCoordinatorId: string | null;
  evidenceItems: EvidenceItem[];
  intakeSource: 'self_service' | 'assisted';
  intakeSiteId: string | null;
  intakeCoordinatorId: string | null;
  acknowledgedInfoUse: boolean;
  accountState: 'none' | 'invited' | 'active';
  version: number;
  appState: AppState;
  receivedAt: string;
  latestReceiptAt: string;
  duplicateFlag: boolean;
  duplicateLinkedToId: string | null;
  updatePending: boolean;
  updateReason: string | null;
  optedIn: boolean;
  publicReviewState: PublicReviewState;
  isListed: boolean;
  anonymizedAt: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface AuditEventDto {
  id: number;
  actorId: string | null;
  actorRole: string;
  viaCoordinatorId: string | null;
  entityType: string;
  entityId: string;
  action: string;
  fromState: string | null;
  toState: string | null;
  reason: string | null;
  createdAt: string;
}

export interface CaseDto {
  id: string;
  creativeRecordId: string;
  referralId: string | null;
  kind: CaseKind;
  state: 'open' | 'resolved';
  reason: string;
  resolutionNote: string | null;
  resolvedAt: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface CreativeHomeResponse {
  record: CreativeRecordDetail | null;
  history: AuditEventDto[];
  cases: CaseDto[];
}

export interface CreateCasePayload {
  kind: 'human_review' | 'withdrawal' | 'profile_correction';
  reason: string;
}

export interface CoordinatorRecordResponse {
  record: CreativeRecordDetail;
  history: AuditEventDto[];
  cases: CaseDto[];
}

export interface CoordinatorProfileUpdatePayload extends UpdateRecordPayload {
  creativeConsented: boolean;
}

export interface ClaimTokenResponse {
  token: string;
  expiresAt: string;
  recordId: string;
  councilReference: string | null;
}

export interface CouncilRecordDetail extends CreativeRecordDetail {
  internalNotes: string;
  isOverdue: boolean;
}

export interface CouncilQueueItem {
  record: CouncilRecordDetail;
  openCaseCount: number;
}

export interface LinkedRecordHistory {
  record: CouncilRecordDetail;
  history: AuditEventDto[];
}

export interface CouncilRecordResponse {
  record: CouncilRecordDetail;
  history: AuditEventDto[];
  cases: CaseDto[];
  linkedRecords: LinkedRecordHistory[];
}

export type OpportunityState = 'draft' | 'published' | 'closed' | 'cancelled';

export type ReferralState =
  | 'interest'
  | 'under_review'
  | 'not_selected'
  | 'offered'
  | 'accepted'
  | 'declined'
  | 'confirmed'
  | 'completed'
  | 'did_not_attend'
  | 'awaiting_follow_up'
  | 'cancelled';

export interface CouncilOpportunityDto {
  id: string;
  title: string;
  kind: string;
  providerName: string;
  description: string;
  eligibility: string;
  cost: string;
  capacity: number;
  usedPlaces: number;
  remainingPlaces: number;
  deadlineDate: string;
  deliveryLocation: string;
  ownerName: string;
  nextStep: string;
  contactRoute: string;
  state: OpportunityState;
  cancelReason: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface OpportunityPayload {
  title: string;
  kind: string;
  providerName: string;
  description: string;
  eligibility: string;
  cost: string;
  capacity: number;
  deadlineDate: string;
  deliveryLocation: string;
  ownerName: string;
  nextStep: string;
  contactRoute: string;
}

export interface ReferralDto {
  id: string;
  creativeRecordId: string;
  creativeDisplayName: string;
  creativeCouncilReference: string | null;
  opportunityId: string;
  opportunityTitle: string;
  opportunityState: OpportunityState;
  origin: 'interest' | 'invitation';
  state: ReferralState;
  practicalInstructions: string | null;
  statusReason: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface VerifiedCandidateDto {
  recordId: string;
  councilReference: string | null;
  displayName: string;
  domain: string;
  subsector: string;
  practice: string;
  generalLocation: string;
  isListed: boolean;
  hasReferral: boolean;
}

export interface OpportunityReferralsResponse {
  opportunity: CouncilOpportunityDto;
  referrals: ReferralDto[];
  candidates: VerifiedCandidateDto[];
}

export interface SiteCoverageItem {
  siteId: string;
  siteName: string;
  recordCount: number;
}

export interface CouncilOverviewResponse {
  windowLabel: string;
  excludesDeviceDraftsNote: string;
  pendingReviews: {
    newOrResubmitted: number;
    underReview: number;
    pendingProfileUpdates: number;
    openCases: number;
    overdue: number;
  };
  recordsByStatus: {
    total: number;
    received: number;
    underReview: number;
    changesRequested: number;
    verified: number;
    declined: number;
    linkedAliasesExcluded: number;
  };
  directoryCoverage: {
    verifiedTotal: number;
    listed: number;
    privateVerified: number;
  };
  opportunities: {
    total: number;
    draft: number;
    published: number;
    closed: number;
    cancelled: number;
  };
  referralsCurrent: {
    total: number;
    interest: number;
    underReview: number;
    offered: number;
    accepted: number;
    confirmed: number;
    completed: number;
    didNotAttend: number;
    awaitingFollowUp: number;
    declined: number;
    notSelected: number;
    cancelled: number;
  };
  referralFunnel: {
    baseStarted: number;
    offered: number;
    accepted: number;
    confirmed: number;
    attended: number;
  };
  exceptions: {
    unresolvedDuplicates: number;
    declinedRecords: number;
    openCases: number;
    cancelledReferrals: number;
  };
  coverageBySource: {
    selfService: number;
    assisted: number;
  };
  coverageBySite: SiteCoverageItem[];
}

export interface NotificationItem {
  id: number;
  summary: string;
  linkPath: string;
  entityType: string;
  action: string;
  createdAt: string;
}

export interface NotificationsResponse {
  disclaimer: string;
  items: NotificationItem[];
}

export interface UploadDto {
  id: string;
  originalFilename: string;
  contentType: string;
  sizeBytes: number;
  exifStripped: boolean;
  approvedForPublic: boolean;
  createdAt: string;
}

export interface PresignedUrlDto {
  url: string;
  expiresInSeconds: number;
}

export interface JobSummaryDto {
  id: number;
  kind: string;
  state: string;
  attempts: number;
  maxAttempts: number;
  runAfter: string;
  lastError: string | null;
  createdAt: string;
  completedAt: string | null;
}

export type SiteKind = 'barangay_hall' | 'school' | 'council_office';
export type StaffRole = 'coordinator' | 'council';

export interface SiteDto {
  id: string;
  code: string;
  name: string;
  kind: SiteKind;
  isActive: boolean;
  createdAt: string;
}

export interface StaffMemberDto {
  id: string;
  email: string;
  displayName: string;
  role: StaffRole;
  siteId: string | null;
  siteName: string | null;
  isActive: boolean;
  activeSessionCount: number;
  createdAt: string;
}

export interface PendingStaffInviteDto {
  id: string;
  email: string;
  displayName: string;
  role: StaffRole;
  siteId: string | null;
  siteName: string | null;
  expiresAt: string;
  createdAt: string;
}

export interface StaffListResponse {
  staff: StaffMemberDto[];
  pendingInvites: PendingStaffInviteDto[];
}

export interface StaffInviteResponse {
  id: string;
  token: string;
  email: string;
  displayName: string;
  role: StaffRole;
  siteId: string | null;
  expiresAt: string;
}

export interface RevokeSessionsResponse {
  revokedCount: number;
}

export interface MessageResponse {
  message: string;
}

export interface TakedownUploadResponse {
  id: string;
  takenDownAt: string;
  reason: string;
}

export interface ExportAccountDto {
  id: string;
  email: string | null;
  displayName: string;
  role: AuthRole;
  createdAt: string;
}

export interface CreativeDataExportDto {
  exportedAt: string;
  notice: string;
  account: ExportAccountDto;
  record: CreativeRecordDetail | null;
  uploads: UploadDto[];
  referrals: ReferralDto[];
  cases: CaseDto[];
  auditHistory: AuditEventDto[];
}

export interface AnonymizeRecordResponse {
  id: string;
  anonymizedAt: string;
  reason: string;
  uploadsDeleted: number;
  sessionsRevoked: number;
}

export type GuidanceTopicId = 'formalization' | 'ip' | 'support';

export interface CouncilGuidanceItem {
  id: string;
  slug: string;
  topic: GuidanceTopicId;
  title: string;
  summary: string;
  points: string[];
  sourceLabel: string;
  lastReviewed: string;
  nextStepLabel: string | null;
  nextStepPath: string | null;
  sortOrder: number;
  isPublished: boolean;
  updatedAt: string;
}

export interface GuidancePayload {
  slug?: string;
  topic: GuidanceTopicId;
  title: string;
  summary: string;
  points: string[];
  sourceLabel: string;
  lastReviewed: string;
  nextStepLabel?: string | null;
  nextStepPath?: string | null;
  sortOrder?: number;
  isPublished?: boolean;
}

export interface ServiceSettingsDto {
  councilInquiryRoute: string;
  updatedAt: string | null;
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
  readonly currentRecord?: CreativeRecordDetail;

  constructor(
    status: number,
    code: string,
    message: string,
    currentRecord?: CreativeRecordDetail,
  ) {
    super(message);
    this.name = 'ApiClientError';
    this.status = status;
    this.code = code;
    this.currentRecord = currentRecord;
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
        const parsed = body as {
          code: string;
          message: string;
          currentRecord?: CreativeRecordDetail;
        };
        return new ApiClientError(res.status, parsed.code, parsed.message, parsed.currentRecord);
      }
    } catch {
      // Fall through to generic HTTP error when body is empty or not JSON.
    }
  }
  return new ApiClientError(res.status, 'http_error', `Request failed (${res.status})`);
}

async function fetchJson<T>(path: string, init?: RequestInit): Promise<T> {
  const headers: Record<string, string> = { Accept: 'application/json' };
  if (init?.body !== undefined && !(init.body instanceof FormData)) {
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

  createRecord: (payload: IntakePayload, idempotencyKey?: string) =>
    fetchJson<CreativeRecordDetail>('/api/v1/records', {
      method: 'POST',
      headers: idempotencyKey ? { 'Idempotency-Key': idempotencyKey } : undefined,
      body: JSON.stringify(payload),
    }),

  myRecord: () => fetchJson<CreativeHomeResponse>('/api/v1/records/me'),

  getRecord: (id: string) =>
    fetchJson<CreativeRecordDetail>(`/api/v1/records/${encodeURIComponent(id)}`),

  updateRecord: (id: string, payload: UpdateRecordPayload, idempotencyKey?: string) =>
    fetchJson<CreativeRecordDetail>(`/api/v1/records/${encodeURIComponent(id)}`, {
      method: 'PATCH',
      headers: idempotencyKey ? { 'Idempotency-Key': idempotencyKey } : undefined,
      body: JSON.stringify(payload),
    }),

  setVisibility: (id: string, optedIn: boolean) =>
    fetchJson<CreativeRecordDetail>(`/api/v1/records/${encodeURIComponent(id)}/visibility`, {
      method: 'PATCH',
      body: JSON.stringify({ optedIn }),
    }),

  createCase: (id: string, payload: CreateCasePayload) =>
    fetchJson<CaseDto>(`/api/v1/records/${encodeURIComponent(id)}/cases`, {
      method: 'POST',
      body: JSON.stringify(payload),
    }),

  coordinatorRecords: (params?: { q?: string; status?: string }) => {
    const query = new URLSearchParams();
    if (params?.q) query.set('q', params.q);
    if (params?.status) query.set('status', params.status);
    const qs = query.toString();
    return fetchJson<CreativeRecordDetail[]>(`/api/v1/coordinator/records${qs ? `?${qs}` : ''}`);
  },

  coordinatorRecord: (id: string) =>
    fetchJson<CoordinatorRecordResponse>(`/api/v1/coordinator/records/${encodeURIComponent(id)}`),

  addCoordinatorNote: (id: string, reason: string) =>
    fetchJson<AuditEventDto>(`/api/v1/coordinator/records/${encodeURIComponent(id)}/notes`, {
      method: 'POST',
      body: JSON.stringify({ reason }),
    }),

  updateCoordinatorProfile: (id: string, payload: CoordinatorProfileUpdatePayload) =>
    fetchJson<CreativeRecordDetail>(
      `/api/v1/coordinator/records/${encodeURIComponent(id)}/profile`,
      {
        method: 'PATCH',
        body: JSON.stringify(payload),
      },
    ),

  issueClaimToken: (id: string) =>
    fetchJson<ClaimTokenResponse>(
      `/api/v1/coordinator/records/${encodeURIComponent(id)}/claim-token`,
      {
        method: 'POST',
      },
    ),

  councilQueue: (params?: { filter?: string; q?: string }) => {
    const query = new URLSearchParams();
    if (params?.filter) query.set('filter', params.filter);
    if (params?.q) query.set('q', params.q);
    const qs = query.toString();
    return fetchJson<CouncilQueueItem[]>(`/api/v1/council/queue${qs ? `?${qs}` : ''}`);
  },

  councilRecord: (id: string) =>
    fetchJson<CouncilRecordResponse>(`/api/v1/council/records/${encodeURIComponent(id)}`),

  updateCouncilNotes: (id: string, internalNotes: string) =>
    fetchJson<CouncilRecordDetail>(`/api/v1/council/records/${encodeURIComponent(id)}/notes`, {
      method: 'PATCH',
      body: JSON.stringify({ internalNotes }),
    }),

  startReview: (id: string) =>
    fetchJson<CouncilRecordDetail>(
      `/api/v1/council/records/${encodeURIComponent(id)}/start-review`,
      {
        method: 'POST',
      },
    ),

  approveRecord: (
    id: string,
    body: { approvePublicContent?: boolean; publicChangesReason?: string },
  ) =>
    fetchJson<CouncilRecordDetail>(`/api/v1/council/records/${encodeURIComponent(id)}/approve`, {
      method: 'POST',
      body: JSON.stringify(body),
    }),

  requestRecordChanges: (id: string, reason: string) =>
    fetchJson<CouncilRecordDetail>(
      `/api/v1/council/records/${encodeURIComponent(id)}/request-changes`,
      {
        method: 'POST',
        body: JSON.stringify({ reason }),
      },
    ),

  declineRecord: (id: string, reason: string) =>
    fetchJson<CouncilRecordDetail>(`/api/v1/council/records/${encodeURIComponent(id)}/decline`, {
      method: 'POST',
      body: JSON.stringify({ reason }),
    }),

  reviewPublicContent: (
    id: string,
    body: { decision: 'approve' | 'request_changes'; reason?: string },
  ) =>
    fetchJson<CouncilRecordDetail>(
      `/api/v1/council/records/${encodeURIComponent(id)}/public-review`,
      {
        method: 'POST',
        body: JSON.stringify(body),
      },
    ),

  resolveDuplicate: (
    id: string,
    body: {
      resolution: 'not_duplicate' | 'link_to_existing';
      targetRecordId?: string;
      reason: string;
    },
  ) =>
    fetchJson<CouncilRecordDetail>(
      `/api/v1/council/records/${encodeURIComponent(id)}/resolve-duplicate`,
      {
        method: 'POST',
        body: JSON.stringify(body),
      },
    ),

  resolveCase: (
    caseId: string,
    body: { outcome: 'reopen_review' | 'uphold_decline' | 'resolved'; resolutionNote: string },
  ) =>
    fetchJson<CouncilRecordResponse>(`/api/v1/council/cases/${encodeURIComponent(caseId)}/resolve`, {
      method: 'POST',
      body: JSON.stringify(body),
    }),

  councilOpportunities: () => fetchJson<CouncilOpportunityDto[]>('/api/v1/council/opportunities'),

  createOpportunity: (payload: OpportunityPayload) =>
    fetchJson<CouncilOpportunityDto>('/api/v1/council/opportunities', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),

  councilOpportunity: (id: string) =>
    fetchJson<CouncilOpportunityDto>(`/api/v1/council/opportunities/${encodeURIComponent(id)}`),

  updateOpportunity: (id: string, payload: OpportunityPayload) =>
    fetchJson<CouncilOpportunityDto>(`/api/v1/council/opportunities/${encodeURIComponent(id)}`, {
      method: 'PATCH',
      body: JSON.stringify(payload),
    }),

  publishOpportunity: (id: string) =>
    fetchJson<CouncilOpportunityDto>(
      `/api/v1/council/opportunities/${encodeURIComponent(id)}/publish`,
      {
        method: 'POST',
      },
    ),

  closeOpportunity: (id: string) =>
    fetchJson<CouncilOpportunityDto>(
      `/api/v1/council/opportunities/${encodeURIComponent(id)}/close`,
      {
        method: 'POST',
      },
    ),

  cancelOpportunity: (id: string, reason: string) =>
    fetchJson<CouncilOpportunityDto>(
      `/api/v1/council/opportunities/${encodeURIComponent(id)}/cancel`,
      {
        method: 'POST',
        body: JSON.stringify({ reason }),
      },
    ),

  opportunityReferrals: (opportunityId: string) =>
    fetchJson<OpportunityReferralsResponse>(
      `/api/v1/council/opportunities/${encodeURIComponent(opportunityId)}/referrals`,
    ),

  inviteCreative: (opportunityId: string, creativeRecordId: string) =>
    fetchJson<ReferralDto>(
      `/api/v1/council/opportunities/${encodeURIComponent(opportunityId)}/invite`,
      {
        method: 'POST',
        body: JSON.stringify({ creativeRecordId }),
      },
    ),

  reviewReferral: (
    referralId: string,
    body: { decision: 'under_review' | 'offer' | 'not_selected'; reason?: string },
  ) =>
    fetchJson<ReferralDto>(`/api/v1/council/referrals/${encodeURIComponent(referralId)}/review`, {
      method: 'POST',
      body: JSON.stringify(body),
    }),

  confirmReferral: (referralId: string, practicalInstructions: string) =>
    fetchJson<ReferralDto>(`/api/v1/council/referrals/${encodeURIComponent(referralId)}/confirm`, {
      method: 'POST',
      body: JSON.stringify({ practicalInstructions }),
    }),

  recordReferralOutcome: (
    referralId: string,
    body: { outcome: 'completed' | 'did_not_attend' | 'awaiting_follow_up'; reason?: string },
  ) =>
    fetchJson<ReferralDto>(`/api/v1/council/referrals/${encodeURIComponent(referralId)}/outcome`, {
      method: 'POST',
      body: JSON.stringify(body),
    }),

  myReferrals: () => fetchJson<ReferralDto[]>('/api/v1/referrals/me'),

  expressInterest: (opportunityId: string) =>
    fetchJson<ReferralDto>(`/api/v1/opportunities/${encodeURIComponent(opportunityId)}/interest`, {
      method: 'POST',
    }),

  respondReferral: (
    referralId: string,
    body: { decision: 'accept' | 'decline'; reason?: string },
  ) =>
    fetchJson<ReferralDto>(`/api/v1/referrals/${encodeURIComponent(referralId)}/respond`, {
      method: 'POST',
      body: JSON.stringify(body),
    }),

  withdrawReferral: (referralId: string, reason: string) =>
    fetchJson<ReferralDto>(`/api/v1/referrals/${encodeURIComponent(referralId)}/withdraw`, {
      method: 'POST',
      body: JSON.stringify({ reason }),
    }),

  requestOutcomeCorrection: (referralId: string, reason: string) =>
    fetchJson<CaseDto>(`/api/v1/referrals/${encodeURIComponent(referralId)}/outcome-correction`, {
      method: 'POST',
      body: JSON.stringify({ reason }),
    }),

  councilOverview: () => fetchJson<CouncilOverviewResponse>('/api/v1/council/overview'),

  notifications: () => fetchJson<NotificationsResponse>('/api/v1/notifications'),

  uploadEvidence: (
    file: File,
    opts?: { creativeRecordId?: string; approvedForPublic?: boolean },
  ) => {
    const form = new FormData();
    form.append('file', file);
    if (opts?.creativeRecordId) {
      form.append('creativeRecordId', opts.creativeRecordId);
    }
    if (opts?.approvedForPublic !== undefined) {
      form.append('approvedForPublic', opts.approvedForPublic ? 'true' : 'false');
    }
    return fetchJson<UploadDto>('/api/v1/uploads', {
      method: 'POST',
      body: form,
    });
  },

  getUploadUrl: (id: string) =>
    fetchJson<PresignedUrlDto>(`/api/v1/uploads/${encodeURIComponent(id)}/url`),

  councilJobs: () => fetchJson<JobSummaryDto[]>('/api/v1/council/jobs'),

  exportRecordsUrl: '/api/v1/council/export/records.csv',
  exportReferralsUrl: '/api/v1/council/export/referrals.csv',

  downloadCsv: async (path: string): Promise<string> => {
    const res = await fetch(path, {
      credentials: 'include',
      headers: { Accept: 'text/csv, application/json' },
    });
    if (!res.ok) {
      throw await parseError(res);
    }
    return res.text();
  },

  councilSites: () => fetchJson<SiteDto[]>('/api/v1/council/sites'),

  createSite: (payload: { code: string; name: string; kind: SiteKind }) =>
    fetchJson<SiteDto>('/api/v1/council/sites', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),

  updateSite: (id: string, payload: { name?: string; isActive?: boolean }) =>
    fetchJson<SiteDto>(`/api/v1/council/sites/${encodeURIComponent(id)}`, {
      method: 'PATCH',
      body: JSON.stringify(payload),
    }),

  councilStaff: () => fetchJson<StaffListResponse>('/api/v1/council/staff'),

  inviteStaff: (payload: {
    email: string;
    displayName: string;
    role: StaffRole;
    siteId?: string;
  }) =>
    fetchJson<StaffInviteResponse>('/api/v1/council/staff/invite', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),

  updateStaff: (id: string, payload: { isActive?: boolean; siteId?: string }) =>
    fetchJson<StaffMemberDto>(`/api/v1/council/staff/${encodeURIComponent(id)}`, {
      method: 'PATCH',
      body: JSON.stringify(payload),
    }),

  revokeStaffSessions: (id: string) =>
    fetchJson<RevokeSessionsResponse>(
      `/api/v1/council/staff/${encodeURIComponent(id)}/revoke-sessions`,
      {
        method: 'POST',
      },
    ),

  acceptStaffInvite: (payload: { token: string; password: string }) =>
    fetchJson<AuthUser>('/api/v1/auth/accept-staff-invite', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),

  requestPasswordReset: (email: string) =>
    fetchJson<MessageResponse>('/api/v1/auth/password-reset/request', {
      method: 'POST',
      body: JSON.stringify({ email }),
    }),

  confirmPasswordReset: (payload: { token: string; newPassword: string }) =>
    fetchJson<MessageResponse>('/api/v1/auth/password-reset/confirm', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),

  recordUploads: (recordId: string) =>
    fetchJson<UploadDto[]>(`/api/v1/records/${encodeURIComponent(recordId)}/uploads`),

  takedownUpload: (uploadId: string, reason: string) =>
    fetchJson<TakedownUploadResponse>(
      `/api/v1/council/uploads/${encodeURIComponent(uploadId)}/takedown`,
      {
        method: 'POST',
        body: JSON.stringify({ reason }),
      },
    ),

  exportMyData: () => fetchJson<CreativeDataExportDto>('/api/v1/records/me/export'),

  anonymizeRecord: (id: string, reason: string) =>
    fetchJson<AnonymizeRecordResponse>(
      `/api/v1/council/records/${encodeURIComponent(id)}/anonymize`,
      {
        method: 'POST',
        body: JSON.stringify({ reason }),
      },
    ),

  councilGuidance: () => fetchJson<CouncilGuidanceItem[]>('/api/v1/council/guidance'),

  createGuidance: (payload: GuidancePayload) =>
    fetchJson<CouncilGuidanceItem>('/api/v1/council/guidance', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),

  updateGuidance: (id: string, payload: GuidancePayload) =>
    fetchJson<CouncilGuidanceItem>(`/api/v1/council/guidance/${encodeURIComponent(id)}`, {
      method: 'PATCH',
      body: JSON.stringify(payload),
    }),

  deleteGuidance: (id: string) =>
    fetchVoid(`/api/v1/council/guidance/${encodeURIComponent(id)}`, {
      method: 'DELETE',
    }),

  retryCouncilJob: (id: number) =>
    fetchJson<JobSummaryDto>(`/api/v1/council/jobs/${encodeURIComponent(String(id))}/retry`, {
      method: 'POST',
    }),

  councilSettings: () => fetchJson<ServiceSettingsDto>('/api/v1/council/settings'),

  updateCouncilSettings: (councilInquiryRoute: string) =>
    fetchJson<ServiceSettingsDto>('/api/v1/council/settings', {
      method: 'PATCH',
      body: JSON.stringify({ councilInquiryRoute }),
    }),
};
