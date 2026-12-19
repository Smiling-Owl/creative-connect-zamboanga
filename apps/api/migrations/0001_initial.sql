-- JUNTO (Creative Connect Zamboanga) — Initial PostgreSQL 16 Schema
-- Enforces domain invariants, RA 10173 privacy boundaries, idempotency, and append-only auditability.

CREATE EXTENSION IF NOT EXISTS pgcrypto;

-- 1. Community hub sites (barangay/SK halls, schools)
CREATE TABLE sites (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    code text NOT NULL UNIQUE,
    name text NOT NULL,
    kind text NOT NULL CHECK (kind IN ('barangay_hall', 'school', 'council_office')),
    is_active boolean NOT NULL DEFAULT true,
    created_at timestamptz NOT NULL DEFAULT now()
);

-- 2. Users (creatives, community coordinators, council administrators)
CREATE TABLE users (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    email text UNIQUE,
    password_hash text,
    display_name text NOT NULL,
    role text NOT NULL CHECK (role IN ('creative', 'coordinator', 'council')),
    site_id uuid REFERENCES sites(id) ON DELETE RESTRICT,
    is_active boolean NOT NULL DEFAULT true,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    CHECK (role <> 'coordinator' OR site_id IS NOT NULL)
);

CREATE INDEX idx_users_site_id ON users(site_id) WHERE site_id IS NOT NULL;
CREATE INDEX idx_users_role ON users(role);

-- 3. Revocable server-side sessions (supports remote device-loss revocation)
CREATE TABLE sessions (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash text NOT NULL UNIQUE,
    device_label text NOT NULL DEFAULT 'browser',
    expires_at timestamptz NOT NULL,
    revoked_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX idx_sessions_user_id ON sessions(user_id);
CREATE INDEX idx_sessions_active ON sessions(token_hash) WHERE revoked_at IS NULL;

-- 4. Creative records, application review state, and public visibility
CREATE SEQUENCE council_reference_seq START 1;

CREATE TABLE creative_records (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id uuid REFERENCES users(id) ON DELETE SET NULL,
    council_reference text UNIQUE,

    -- Identity & classification (RA 11904 Section 3 domain + sub-sector + free-text practice)
    display_name text NOT NULL,
    legal_name text NOT NULL,
    domain text NOT NULL,
    subsector text NOT NULL,
    practice text NOT NULL,
    skills jsonb NOT NULL DEFAULT '[]'::jsonb,
    general_location text NOT NULL,
    interests jsonb NOT NULL DEFAULT '[]'::jsonb,

    -- Follow-up & private contact (never projected publicly)
    followup_mode text NOT NULL CHECK (followup_mode IN ('own_channel', 'coordinator_mediated')),
    followup_channel text,
    followup_coordinator_id uuid REFERENCES users(id) ON DELETE SET NULL,
    CHECK (
        (followup_mode = 'own_channel' AND followup_channel IS NOT NULL AND length(btrim(followup_channel)) > 0)
        OR (followup_mode = 'coordinator_mediated' AND followup_coordinator_id IS NOT NULL)
    ),

    -- Work evidence items: [{ id, kind, label, summary, approvedForPublic }]
    evidence_items jsonb NOT NULL DEFAULT '[]'::jsonb,

    -- Provenance (actor-derived; never client-forged)
    intake_source text NOT NULL CHECK (intake_source IN ('self_service', 'assisted')),
    intake_site_id uuid REFERENCES sites(id) ON DELETE RESTRICT,
    intake_coordinator_id uuid REFERENCES users(id) ON DELETE SET NULL,
    acknowledged_info_use boolean NOT NULL DEFAULT false,
    internal_notes text NOT NULL DEFAULT '',

    -- Account claiming & concurrency version
    account_state text NOT NULL DEFAULT 'none' CHECK (account_state IN ('none', 'invited', 'active')),
    version integer NOT NULL DEFAULT 1 CHECK (version >= 1),
    last_confirmed_at timestamptz,

    -- Application review state machine
    app_state text NOT NULL DEFAULT 'received'
        CHECK (app_state IN ('received', 'under_review', 'changes_requested', 'verified', 'declined')),
    received_at timestamptz NOT NULL DEFAULT now(),
    latest_receipt_at timestamptz NOT NULL DEFAULT now(),
    duplicate_flag boolean NOT NULL DEFAULT false,
    duplicate_linked_to_id uuid REFERENCES creative_records(id) ON DELETE RESTRICT,
    update_pending boolean NOT NULL DEFAULT false,
    update_reason text,

    -- Public visibility (independent opt-in; never auto-publishes on verification)
    opted_in boolean NOT NULL DEFAULT false,
    public_review_state text NOT NULL DEFAULT 'not_submitted'
        CHECK (public_review_state IN ('not_submitted', 'pending', 'approved', 'changes_needed')),
    approved_public_fingerprint text,

    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

-- One creative record per active user account
CREATE UNIQUE INDEX idx_creative_records_unique_user
    ON creative_records(user_id) WHERE user_id IS NOT NULL;

CREATE INDEX idx_creative_records_app_state ON creative_records(app_state);
CREATE INDEX idx_creative_records_intake_site ON creative_records(intake_site_id) WHERE intake_site_id IS NOT NULL;
CREATE INDEX idx_creative_records_followup_coord ON creative_records(followup_coordinator_id) WHERE followup_coordinator_id IS NOT NULL;
CREATE INDEX idx_creative_records_duplicate_link ON creative_records(duplicate_linked_to_id) WHERE duplicate_linked_to_id IS NOT NULL;

-- Partial index for public directory listing (verified AND opted_in AND public_review_state = 'approved' AND not linked alias)
CREATE INDEX idx_creative_records_public_directory
    ON creative_records(domain, subsector, general_location)
    WHERE app_state = 'verified'
      AND opted_in = true
      AND public_review_state = 'approved'
      AND duplicate_linked_to_id IS NULL;

-- 5. Single-use expiring tokens for claiming an existing assisted creative record
CREATE TABLE claim_tokens (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    creative_record_id uuid NOT NULL REFERENCES creative_records(id) ON DELETE CASCADE,
    token_hash text NOT NULL UNIQUE,
    issued_by_user_id uuid NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    expires_at timestamptz NOT NULL,
    claimed_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX idx_claim_tokens_record_id ON claim_tokens(creative_record_id);

-- 6. Opportunities managed by council staff
CREATE TABLE opportunities (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    title text NOT NULL,
    kind text NOT NULL,
    provider_name text NOT NULL,
    description text NOT NULL,
    eligibility text NOT NULL,
    cost text NOT NULL,
    capacity integer NOT NULL CHECK (capacity >= 1),
    deadline_date date NOT NULL,
    delivery_location text NOT NULL,
    owner_name text NOT NULL,
    next_step text NOT NULL,
    contact_route text NOT NULL,
    state text NOT NULL DEFAULT 'draft' CHECK (state IN ('draft', 'published', 'closed', 'cancelled')),
    cancel_reason text,
    created_by_user_id uuid REFERENCES users(id) ON DELETE SET NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX idx_opportunities_state ON opportunities(state);
CREATE INDEX idx_opportunities_deadline ON opportunities(deadline_date);

-- 7. Referrals (at most one referral record per creative + opportunity ever)
CREATE TABLE referrals (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    creative_record_id uuid NOT NULL REFERENCES creative_records(id) ON DELETE RESTRICT,
    opportunity_id uuid NOT NULL REFERENCES opportunities(id) ON DELETE RESTRICT,
    origin text NOT NULL CHECK (origin IN ('interest', 'invitation')),
    state text NOT NULL CHECK (state IN (
        'interest',
        'under_review',
        'not_selected',
        'offered',
        'accepted',
        'declined',
        'confirmed',
        'completed',
        'did_not_attend',
        'awaiting_follow_up',
        'cancelled'
    )),
    practical_instructions text,
    status_reason text,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (creative_record_id, opportunity_id)
);

CREATE INDEX idx_referrals_opportunity_state ON referrals(opportunity_id, state);
CREATE INDEX idx_referrals_creative_id ON referrals(creative_record_id);

-- 8. Council review cases (human review, outcome correction, profile correction, withdrawal)
CREATE TABLE cases (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    creative_record_id uuid NOT NULL REFERENCES creative_records(id) ON DELETE RESTRICT,
    referral_id uuid REFERENCES referrals(id) ON DELETE RESTRICT,
    kind text NOT NULL CHECK (kind IN ('human_review', 'outcome_correction', 'profile_correction', 'withdrawal')),
    state text NOT NULL DEFAULT 'open' CHECK (state IN ('open', 'resolved')),
    requested_by_user_id uuid REFERENCES users(id) ON DELETE SET NULL,
    via_coordinator_id uuid REFERENCES users(id) ON DELETE SET NULL,
    reason text NOT NULL CHECK (length(btrim(reason)) > 0),
    resolution_note text,
    resolved_by_user_id uuid REFERENCES users(id) ON DELETE SET NULL,
    resolved_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX idx_cases_record_state ON cases(creative_record_id, state);
CREATE INDEX idx_cases_open ON cases(state) WHERE state = 'open';

-- 9. Idempotency keys for safe offline coordinator queue retries
CREATE TABLE idempotency_keys (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    actor_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    idempotency_key text NOT NULL,
    endpoint text NOT NULL,
    response_status integer NOT NULL,
    response_body jsonb NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (actor_id, idempotency_key)
);

-- 10. Append-only audit events (single source of history, timelines, and in-app notifications)
CREATE TABLE audit_events (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    actor_id uuid REFERENCES users(id) ON DELETE SET NULL,
    actor_role text NOT NULL CHECK (actor_role IN ('guest', 'creative', 'coordinator', 'council', 'system')),
    via_coordinator_id uuid REFERENCES users(id) ON DELETE SET NULL,
    entity_type text NOT NULL CHECK (entity_type IN ('creative_record', 'opportunity', 'referral', 'case', 'account', 'session')),
    entity_id uuid NOT NULL,
    action text NOT NULL,
    from_state text,
    to_state text,
    reason text,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX idx_audit_events_entity ON audit_events(entity_type, entity_id, id DESC);
CREATE INDEX idx_audit_events_created_at ON audit_events(created_at DESC);
