# Progress Tracker

Last updated: 2026-12-22.

## Milestone 4: Pre-Launch Prep (`bootstrap_admin`, Configurable Inquiry Route, `Origin` CSRF Guard, & CI Security Audits) — 2026-12-22 (`feature/milestone-4-prelaunch`)

- **Configurable Council Inquiry Contact Route**: Added migration `0006_service_settings.sql` (`service_settings` table seeded with `council_inquiry_route`), `Role::Council` endpoints `GET /api/v1/council/settings` and `PATCH /api/v1/council/settings` (`apps/api/src/routes/admin.rs`, audited via `service_settings_updated`, registered in `ApiDoc`), and updated `GET /api/v1/public/directory` and `/public/directory/{id}` to read the live `service_settings` value (with `COUNCIL_INQUIRY_ROUTE` env fallback).
- **Production `bootstrap_admin` CLI**: Added `apps/api/src/bin/bootstrap_admin.rs` (`#![forbid(unsafe_code)]`, idempotent creation of `role = 'council'` admin + optional initial site, logs `admin_bootstrapped`, never inserts demo data) and packaged `/usr/local/bin/bootstrap_admin` into `apps/api/Dockerfile`.
- **`Origin` CSRF Guard & Integration Tests**: Added `allowed_origin` to `AppState` and `origin_csrf_middleware` (`apps/api/src/security.rs`, layered in `routes/mod.rs`) rejecting cross-origin `POST`/`PATCH`/`PUT`/`DELETE` requests with `403`, verified by `apps/api/tests/prelaunch_integration.rs`.
- **CI Security Audits & Docs**: Added `cargo audit` (with `cargo generate-lockfile`) to the `api` job and `npm audit --omit=dev --audit-level=high` to the `web` job in `.github/workflows/check.yml`, and updated `deploy/.env.prod.example`, `README.md`, and `context/progress-tracker.md`.

## Milestone 3B: Dead-Letter Job Retry, Observability, Deployment Templates, & API Docker CI — 2026-12-22 (`feature/milestone-3b`)

- **Dead-Letter Job Retry**: Added `POST /api/v1/council/jobs/{id}/retry` (`Role::Council`, locks `jobs` row `FOR UPDATE`, rejects non-`dead_letter` with `409`, resets to `queued` with `attempts = 0`, logs `job_retried` in `audit_events`) and wired the **Retry job** action into `CouncilJobsPanel.svelte` on `M01`.
- **Prometheus `/metrics` & HTTP Counters**: Added pure-std `MetricsRegistry` + `metrics_middleware` and `GET /metrics` (`text/plain; version=0.0.4`, optional `METRICS_BEARER_TOKEN` Bearer auth, HTTP request/status counters, SQLx pool gauges, live Postgres job state gauges, zero PII).
- **Optional Env-Gated Sentry Hook**: Added `SentryConfig::parse` and `ErrorReporter` (`apps/api/src/observability.rs`), complete no-op when `SENTRY_DSN` is unset, PII-free fire-and-forget reporting when configured.
- **Deployment Templates & Full Docker CI**: Added `fly.toml` (`sin` region), `deploy/Caddyfile`, `deploy/.env.prod.example`, and updated `.github/workflows/check.yml` (`packaging` job) to build both `apps/web/Dockerfile` and `apps/api/Dockerfile` via Buildx with GHA caching.

## Milestones 3C & 3D: RA 10173 Privacy, Guidance CMS, Exception E2E, & OpenAPI Typegen CI — 2026-12-22 (`feature/milestone-3cd`)

- **Milestone 3C (RA 10173 DSAR Export, Audited Withdrawal Anonymization, & Postgres Council Guidance CMS)**:
  - Added migration `0005_privacy_and_guidance.sql` (`anonymized_at` on `creative_records`, relaxed `creative_records_followup_check` when anonymized, `'guidance'` added to `audit_events_entity_type_check`, `guidance_items` table + 8 seeded cards).
  - Added `GET /api/v1/records/me/export` (`CreativeDataExportDto` excluding `internalNotes` and council-only audit events, logging `data_export_requested`) and `C02` JSON download UI.
  - Added `POST /api/v1/council/records/{id}/anonymize` (requires `withdrawal` case, scrubs PII, resolves open withdrawal cases, deletes uploads, revokes creative sessions & scrubs user account, logs `record_anonymized`) and `M02` danger panel.
  - Updated `GET /api/v1/public/guidance` to query `guidance_items`, added Council CMS routes (`GET/POST/PATCH/DELETE /api/v1/council/guidance`), and built `CouncilGuidanceView.svelte` (`/council/guidance`).
- **Milestone 3D (Exception-Path E2E & Automated OpenAPI TypeScript Typegen CI)**:
  - Added `apps/api/src/bin/dump_openapi.rs` and `ApiDoc` coverage unit test in `apps/api/src/routes/mod.rs`.
  - Updated `.github/workflows/check.yml` and `.github/workflows/ci.yml` to run `dump_openapi` -> `openapi-typescript` -> `svelte-check` on CI.
  - Added `apps/web/e2e/exceptions.spec.ts` covering decline -> human review -> reopen, duplicate linking, capacity-1 lock + cancellation cascade, staff invite -> remote session revocation, DSAR + anonymization + Guidance CMS publish/unpublish, and keyboard navigation.

## Milestone 3A: Staff & Site Admin, Recovery, Takedown, & Packaging CI — 2026-12-21 (`feature/milestone-3`)

- **Wave 1 (Staff & Site Admin, Remote Session Revocation, Real Password Reset, & Scheduled Digests)**:
  - Added migration `0003_staff_admin_and_recovery.sql` (`password_reset_tokens`, `staff_invitations`).
  - Added `Role::Council`-only endpoints (`apps/api/src/routes/admin.rs`): site CRUD (`GET/POST/PATCH /api/v1/council/sites`), staff roster & pending invites (`GET /api/v1/council/staff`), staff invitation (`POST /api/v1/council/staff/invite`), staff activation/site assignment (`PATCH /api/v1/council/staff/{id}` revoking sessions on deactivation), and remote session revocation (`POST /api/v1/council/staff/{id}/revoke-sessions`).
  - Added rate-limited `POST /api/v1/auth/accept-staff-invite`, `POST /api/v1/auth/password-reset/request` (generic `200`, zero email enumeration), and `POST /api/v1/auth/password-reset/confirm` (revokes all active sessions).
  - Added idempotent-per-UTC-day `enqueue_scheduled_digests` (`overdue_review_digest`, `profile_refresh_reminder`) and hourly scheduler task in `main.rs`.
  - Built `CouncilAdminView.svelte` (`/council/admin`), Staff invite tab on `AccessView.svelte`, and real password reset forms on `RecoveryView.svelte`.
- **Wave 2 (Upload Previews, Audited Takedown, & Docker/Backup-Restore CI)**:
  - Added migration `0004_upload_takedown.sql` (`taken_down_at`, `takedown_reason`, `taken_down_by_user_id`).
  - Added `ObjectStorage::delete`, `GET /api/v1/records/{id}/uploads`, `POST /api/v1/council/uploads/{id}/takedown` (unlinks evidence item, logs `upload_taken_down`, deletes stored object, returns `404` on `/url` & `/download`).
  - Wired safe upload previews in `PublicProfileCard.svelte`, upload inspection & takedown in `CouncilRecordView.svelte`, expanded E2E journeys, and added `packaging` CI job in `.github/workflows/check.yml` verifying migrations, `pg_dump` backup/restore, and `apps/web/Dockerfile`.

## Milestone 2: Uploads, Durable Jobs, Audited Exports, Hardening & Packaging — 2026-12-21 (`feature/milestone-2`)

- **Wave 1 (Protected Evidence Uploads & Postgres `SKIP LOCKED` Job Worker)**:
  - Added migration `0002_uploads_and_jobs.sql` (`evidence_uploads` with 5 MiB / MIME constraints + `jobs` with `idx_jobs_claimable`).
  - Added pure Rust magic-byte validation & JPEG/PNG/WebP EXIF/metadata stripping (`apps/api/src/domain/media.rs`), dual `LocalFsStorage` / SigV4 `S3Storage` (`apps/api/src/storage.rs`), protected upload/URL/download routes (`apps/api/src/routes/uploads.rs`), and optional `minio` profile in `docker-compose.yml`.
  - Added `Noop` / `Resend` / `Semaphore` `NotificationClient`, transactional `enqueue_job` wired into council/referral transitions, `FOR UPDATE SKIP LOCKED` `process_next_job` with exponential backoff & `dead_letter`, 5s background worker with graceful shutdown, `GET /api/v1/council/jobs`, optional upload UI in `R01`/`C02`, and `CouncilJobsPanel` in `M01`.
- **Wave 2 (Audited CSV Exports, Security Hardening, Production Packaging, & Backups)**:
  - Added `GET /api/v1/council/export/records.csv` and `/referrals.csv` with OWASP formula-injection neutralization, internal-notes exclusion, `audit_events` logging, and UI download controls in `CouncilOverviewPanel.svelte`.
  - Added HTTP security headers middleware and sliding-window `AuthRateLimiter` (`429 rate_limited`) on `/auth/login`, `/auth/signup`, and `/auth/claim`.
  - Added multi-stage `apps/api/Dockerfile`, `apps/web/Dockerfile`, `apps/web/nginx.conf`, `docker-compose.prod.yml`, `scripts/backup-postgres.sh`, and `scripts/verify-restore.sh`.

## Pilot Readiness Refactor (Svelte 5 + Rust + PostgreSQL 16) — 2026-12-20 (`refactor/structure`)

Implemented the complete Milestone 1 full-stack modular monolith across Phases 1–8 on branch `refactor/structure` (previous React browser-only prototype archived on `backup/react-prototype-2026-12-20` and `main`):

- **Phase 1 (Auth, Policy, Audit, Seeder, CI Postgres)**: Argon2id password hashing, SHA-256 revocable HttpOnly `SameSite=Lax` sessions, single-use account-claim tokens, pure role/site `policy.rs`, transactional `audit.rs`, idempotent `seed.rs` (fictional `.invalid` data), Svelte 5 auth store, `A01`/`A02` views, `AccessDenied` guard, and Postgres 16 CI service container.
- **Phase 2 (Public Discovery & Guidance `P01–P06`)**: Allow-listed public directory (with case-insensitive `skill` filter), `/public/directory/{id}`, `/public/opportunities/{id}`, `/public/guidance` (8 prepared demo cards), dynamic routes, bounded `pendingOpportunityId`, and `P01–P06` Svelte views.
- **Phase 3 (Shared Intake, Privacy Choices, & Creative Home `R01–R02`, `C01–C02`)**: RA 11904 domain/sub-sector validation, SHA-256 `public_content_fingerprint`, `CCZ-XXXX` references, possible-duplicate flagging, `changes_requested` resubmission, instant visibility opt-out, `human_review`/`withdrawal` cases, and `R01–R02`/`C01–C02` views.
- **Phase 4 (Coordinator Workspace `F01–F02` & Encrypted Offline Sync)**: Transactional `Idempotency-Key` replay, `409 version_conflict` with `currentRecord` snapshot, site-scoped coordinator endpoints (list, detail, follow-up notes, consented profile updates, claim-token issuance), Web Crypto 256-bit `AES-GCM` IndexedDB offline queue with automatic wipe on logout, field-by-field `conflictDiff`, and static-only Service Worker skipping `/api/`.
- **Phase 5 (Council Review Queue `M01`, Application Review `M02`, Duplicate Linking, & Cases)**: 10 council endpoints enforcing review-before-approve, duplicate blocking, separate membership vs public-content approval, non-merging duplicate linking with separately stored `linkedRecords` histories, case resolution (`reopen_review`, `uphold_decline`, `resolved`), and `M01`/`M02` views.
- **Phase 6 (Opportunities `M03–M04`, Referral Tracker `M05`, Capacity Locking, & Creative Referrals `C03`)**: Row-locked (`SELECT ... FOR UPDATE`) capacity enforcement, material-edit reconfirmation revert, cancellation cascade, coordinator-relayed responses/withdrawals/outcome corrections, private verified candidate invitations, outcome corrections, and `M03–M05`/`C03` views.
- **Phase 7 (Council Overview Reporting & Role-Scoped Notifications)**: Live `GET /api/v1/council/overview` (excluding duplicate aliases from record totals, cumulative `referralFunnel` with chronological `outcome_corrected` reversal/re-completion tracking) and `GET /api/v1/notifications` (excluding internal notes and duplicate events from creative/coordinator feeds), wired into `M01`, `F01`, `C01`, and `C03`.
- **Phase 8 (Full-Stack E2E CI, Legacy Root Cleanup, & Docs)**: Added full-stack Playwright + `@axe-core/playwright` E2E & accessibility suite in `apps/web/e2e/`, updated `.github/workflows/check.yml` and `.github/workflows/ci.yml` (preserving required branch-protection job names), retired superseded root React prototype files, and updated `README.md` and `context/progress-tracker.md`.

## Support and guidance preparation — 2026-12-20

- Expanded P06 from three placeholder cards to eight prepared demo guidance cards across Registration and permits, Work and rights, and Support and referrals, each with practical points, a next-step link where useful, a neutral source label, and a last-reviewed date.
- Added a topic filter (accessible pressed states and live result count), an explicit prepared-for-council-review disclaimer, and next-step actions to registration, help route, opportunities, and the directory. No real authorities are named or linked, and the copy stays labeled as pending council confirmation.

## Creative sub-sector taxonomy — 2026-12-20

- Team-approved extension: capture a required creative sub-sector under the chosen domain, alongside the existing domain and free-text specific practice. Sub-sector options are a demo transcription of the industry lists in RA 11904 Section 3 (for example Traditional Cultural Expressions → Gastronomy and culinary practices) and are labeled as pending council confirmation.
- Domain and sub-sector are validated together; both join the allow-listed public projection, public-content fingerprint, and directory filters/search. Wired through intake, review readback, profile editing, conflict diff, coordinator/council record views, and fixtures.
- Persisted shape advances to schema version 5 with the existing compatibility reset notice.

## Governance and frontend refurnish — 2026-12-16

- Merged PR #2 (`25983f9`) and PR #3 (`45600f4`) into `main`.
- Enabled `main` branch protection: required checks `Typecheck, lint, unit tests, build` and `Browser journeys and accessibility`, strict up-to-date branches, PR required (0 required approvals for sole-maintainer merges), linear history, no force pushes/deletions, conversation resolution, admins enforced.
- Refurnished the frontend across all screens: refined tokens (16 px body, tighter type scale, new radii/surface/soft-shadow tokens), quieter card borders and elevation, softer secondary buttons and inputs, tone-accented notices, compact modern demo-controls panel, app shell sticky footer, borderless council overview wrapper with raised bento blocks, and filter/action layout polish. No markup, route, copy, label, domain-rule, or component-behavior changes.
- Verification: typecheck, lint, 206 unit tests, production build (CSS 6.62 KB gzip; JS 134.82 KB gzip), 82/82 Playwright browser/accessibility tests; visual screenshots checked at desktop and 360 px mobile. No external requests, fonts, filters, or backdrop blur added.

## Architecture guards — 2026-12-16

- Added `src/test/architecture.test.ts` (4 tests) guarding domain purity (no React/storage/browser globals, no `Date.now`/`Math.random`, local-only imports), state dependency direction, view access through the demo store rather than persistence, and route-ID dispatch coverage against `routes.ts`.
- Updated GitHub Actions workflow to `actions/checkout@v7`, `actions/setup-node@v7`, and `actions/upload-artifact@v7` to remove the Node.js 20 deprecation warnings.
- Verification: typecheck, lint, 206 unit tests, production browser suite via CI.

## Refactor hardening — 2026-12-16

- Added `src/state/store.test.tsx` (10 tests) covering deterministic demo time, provider baseline, successful/failed `run` behavior, clock advance, `failNextSend` consumption, persona/settings/access/intake UI updates, localStorage persistence, stored-data notice dismissal, reset baseline, and missing-provider error.
- Extracted coordinator conflict-diff logic into `src/views/coordinator/conflictDiff.ts` with tests for follow-up/evidence text, changed-field detection, and matching records.
- Formatted the screen/component TSX files for readability (print width 120, single quotes, trailing commas) without changing behavior, labels, routes, or styling.
- Verification: typecheck, lint, 202 unit tests, production build, 82/82 Playwright browser/accessibility tests, `git diff --check`.

## Prototype screen refactor — 2026-12-16

Behavior-preserving refactor of the current prototype screens and helpers:

- `App.tsx` now mounts the router/provider only; `src/app/AppShell.tsx` owns layout, focus restoration, and explicit view-ID dispatch. Removed the unreachable build-status placeholder branch and its `.placeholder` CSS.
- Extracted `src/app/navigation.ts` (role-aware coordinator/council tab active state, with tests), `src/app/focus.ts` (shared intake focus targets), and shared `VIEWS` guidance remains intact.
- Split screen modules: `views/public/` (Welcome, Directory, PublicProfile, Opportunities/OpportunityPage, OpportunityDetail, Guidance, Access, Recovery, public copy); `views/intake/` (IntakeForm, IntakeReview, CreativeHome, helpers, referral view); `views/coordinator/` (CoordinatorWorkspace, QueueCard/ConflictDiff, AssistedRecord); `views/council/` (CouncilView, CouncilQueue, CouncilRecord, CreativeProfileView, OpportunityManagement, OpportunityEditor, ReferralTracker, caseLabel, opportunity editor helpers). Old plural screen files remain thin re-exports.
- Extracted `opportunityFieldTarget` for opportunity validation focus mapping and added tests; added intake-helper tests; fixed a duplicate `useDemo()` call in `CreativeReferralView`.
- Verification: typecheck, lint, 189 unit tests, production build, and 82/82 Playwright browser/accessibility tests pass; `git diff --check` clean. No route, label, accessible-name, domain-rule, or visual changes. Chromium was installed locally for the browser suite.
- CI follow-up (same branch): Ubuntu/Chromium font metrics made the non-wrapping prototype marker 2px wider than the 320px viewport. The marker now allows wrapping and is capped at 100% on narrow screens; verified on GitHub Actions.

## Development pipeline — 2026-12-16

Added `.github/workflows/ci.yml` and `context/development-pipeline.md`. CI runs typecheck, lint, unit tests, and build in one job and Playwright browser/accessibility tests in a second job for PRs to `main`, pushes to `main`, and manual dispatch. Documented branch/PR flow, verification expectations, release/phase gates, and pipeline evolution rules. This adds automation/documentation only; no application code, dependencies, hosting, deployment, or secrets were added. Branch protection is documented as a maintainer step, not claimed as configured.

## Context reframing — 2026-12-16

The canonical context now frames Creative Connect Zamboanga as a long-term product commitment rather than a one-week ideathon or MVP-only project. The current phase remains the browser-only, fictional-data prototype already implemented below; no new backend, real data, authentication, integrations, or production operations were authorized. Historical MVP/ideathon entries below are retained as accurate history of the completed prototype phase.

## GitHub publication — 2026-11-06

User authorized publishing the corrected JUNTO/Vinta refinements to GitHub. The reviewed application/test revision is `dbd0423b673f3c0e8c70c71d97a37464c824083b` (180 unit tests and 82 browser tests passed in the preceding refinement session). Fetch confirmed `origin/main` at `e003e3820f5d69301dcac45d7ede8b78ce22b2ef`, one commit behind, with no divergent changes; the main checkout was clean. Integration uses a fast-forward and normal push, preserving history. These notes are documentation-only after the verified revision. This authorization does not deploy or change access to the saved Sites version.

## Sites baseline correction — 2026-11-05

The first Sites preparation incorrectly used `feature/mvp-completion` before the Vinta and JUNTO revisions. User identified the visual regression. That Sites version 1 is obsolete for client review; it was never deployed. The authoritative baseline for this correction is current `main`, `e003e3820f5d69301dcac45d7ede8b78ce22b2ef`, including modern Vinta v2 and the supplied JUNTO logo/favicon. The clean Vinta checkout was fast-forwarded to that baseline before editing.

Correction scope: preserve design tokens/CSS, layout, hero, navigation/phone menu, typography, branding/assets, council numeral styling, and the Apple/GOV.UK/Linear/Stripe principles in `ui-context.md`; reapply only the reviewed public-preview wording and fictional/browser-local disclosure improvements. GPT-6 Luna implements; GPT-6.1 Sol independently verifies against the correct baseline. Add a welcome regression covering the loaded JUNTO logo and actual hero/action colours so a pre-theme snapshot cannot silently pass again.

Working source: `E:/side-work/hermosa-vinta-theme`, `feature/vinta-modern`. Sites source: `E:/side-work/sites/creative-connect-client-review`; preserve its `.git` and `.openai/hosting.json` and reuse the same private Site ID `appgprj_6aec85fad8688191957bba5d8a6432a4`. Save a corrected version without deployment. No new backend, integration, dependencies, or GitHub main changes are authorized by this correction. Verification and the corrected saved version are recorded below after completion; historical MVP/theme checks below are not current-session evidence.

Completed: private **JUNTO — Vinta Client Review**, saved **version 2**, ID `appgprj_6aec85fad8688191957bba5d8a6432a4~appgver_f430df542e0081918a9ca0a029d5f33e`; Sites source SHA `adc3148d6124e6ad41cc9f40fd950eb61f701690`. Archive accepted; no deployment ID and no live URL. Version 1 is superseded, not deleted.

- GPT-6.1 Sol approved after independent raw-hash comparison: design CSS/tokens, JUNTO assets/favicon, hero markup, overview numerals, routes, index, and design-principle context match main `e003e382` byte-for-byte. Corrected staging matches the reviewed source. Domain, state, fixtures, and dependency files have no changes.
- Current-session final checks: typecheck/lint/build pass; 180 unit tests; **82/82 browser tests** (1.8 minutes); diff check clean. Tests cover loaded JUNTO logos, home link, actual Vinta colours, mobile Menu, role journeys, all-route accessibility/viewport checks. The longer first label caused real 320 px overflow and was shortened to **Prototype · fictional · this browser only**; final suite is green after that repair.
- Root visual checks: welcome plus council/creative previews at 320/1280 px, with one confirmation batch after the label repair. No final overflow. Local packaged preview at port 4197 and logo both return HTTP 200.
- Sites build: 134.64 KB gzipped JS, 5.92 KB gzipped CSS. Seven packaged files include index, CSS, JS, hosting manifest, two JUNTO PNGs, and favicon; no source credentials. README/SITES record the corrected source and save-only boundary. Original pre-theme checkout is explicitly marked superseded to prevent reuse.
- No GitHub main merge/push or deployment was performed. Presenter-laptop rehearsal, real browser zoom, and manual screen-reader checks remain human handoffs.

## Current Phase

The original prototype phase (Features 01–09, historically labeled MVP) is implemented, verified, and integrated: `main` was fast-forwarded to `feature/mvp-completion` at `e9b44e7c8db9b29e5ae6161bb4ebef4a7f2483fb` and pushed to `origin/main` on 2026-10-28 (local and remote hashes matched). The project continues as a long-term product; next-phase scope requires explicit approval. Remaining prototype-phase items are human handoffs (presenter laptop, non-builder rehearsal, manual screen reader, real 200% zoom) and team decisions, not unbuilt features.

## Current Goal

Continue the long-term product with the current browser-only prototype phase as the approved baseline. Next-phase scope, architecture, real-data governance, and production work require explicit approval; no such work is authorized by the context reframing. Remaining prototype-phase handoffs are the presenter-laptop step in `DEMO.md` and manual accessibility checks. Features 08–09 used a Claude Haiku 5.5 worker with independent Claude Sonnet 5.5 verification, as the user requested on 2026-10-28; Features 05–07 used the earlier GPT-6 Luna / GPT-6.1 Sol routing. Root (orchestrator) owns scope, integration, documentation, and final verification.

## Milestones

| # | Milestone / feature spec | Status | Notes |
|---|---|---|---|
| 0 | Planning and project context | DONE | Baseline commit 8f6aa3c. |
| 01 | Foundation and demo shell | DONE, accepted gaps below | Existing commit 1dc8db3; Sol Senior re-reviewed the foundation. |
| 02 | Domain state, permissions, fixtures | DONE, accepted gaps below | Existing commit 1dc8db3; later regression checks extend it. |
| 03 | Public discovery, guidance, simulated access | DONE at Feature 03 scope | Code commit e860df9; P01–P06/A01–A02. Feature 04 completes the post-intake opportunity return. |
| 04 | Shared intake, privacy, application status | DONE at Feature 04 scope | Code bc30efe plus classification revision 45f9439; R01/R02/C01, assisted capture, corrections and human-review requests. |
| 05 | Coordinator workspace/offline simulation | DONE (branch) | Code 8295749; GPT-6.1 Sol approved; covered by full-journey suite. |
| 06 | Council review/corrections/profile maintenance | DONE (branch) | Code f79dda4; covered by full-journey suite. |
| 07 | Opportunities/referrals/outcomes | DONE (branch) | Code d7773b2; covered by full-journey suite. |
| 08 | Council overview/reporting/notifications | DONE (branch) | Code 352c9d3; Sonnet 5.5 approved after one repair batch. |
| 09 | Full-journey verification/demo packaging | DONE (branch), human handoffs open | Tests/README/DEMO.md in the Feature 09 commit; no production changes. Presenter-laptop and non-builder rehearsal pending. |

Dependency order: 01 -> 02 -> {03, 04, 07} -> {05, 06} -> 08 -> 09.

## Vinta theme — modern revision (v2), 2026-10-28

User feedback on the merged theme: "right theme, some philosophies right, but it looks old". Branch `feature/vinta-modern`; rules in `ui-context.md` → "Modern revision (v2)".

- Haiku 5.5 implemented in five passes (v2 build, polish, verifier repairs, phone Menu); Sonnet 5.5 verified three times (CHANGES REQUIRED with a broken ≥900 px header grid and a WCAG 2.4.11 focus-obscured failure, then APPROVE). Root reviewed screenshots each pass and applied the final fixes: Menu icon `content`, Escape scoped to the header, menu closing on Back/Forward via render-time state reset, coordinator columns aligned to start.
- Result: 72 rem layout with a 44 rem reading/form default (fails safe without `:has()`), 800-weight display type, dark P01 hero with yellow primary action and layered sail, equal tinted entry tiles, borderless ringed cards, segmented pill navigation (sticky only at ≥ 1150 px with matching `scroll-padding-top`), phone **Menu** disclosure below 900 px, segmented intake steps, borderless fieldsets with 44 px option rows, soft dotted badges, M01 big numerals with white cards and one yellow accent.
- Header heights: phone (collapsed, 320×568) 177 px guest, 195 px others; desktop about 103–152 px (900–1149 static), 103–121 px sticky at ≥ 1150.
- Results: typecheck/lint clean; `npm test` 180/180; e2e 82/82 (new phone-menu test incl. Escape scope and Back); CSS 5.95 KB gzip, JS 134.75 KB gzip; no external requests, fonts, images, filters, or backdrop blur; reverse-Tab focus check 0 hidden targets across 25 viewport/page combinations.
- Integrated: `main` fast-forwarded to `74e5a34` and pushed to `origin/main` on 2026-10-28. Rerun on `main` after a clean `npm ci`: typecheck/lint clean, 180/180 unit, 82/82 e2e, build 5.95 KB CSS / 134.75 KB JS gzip, `git diff --check` clean.
- Open: Safari/Firefox untested; visually hidden overview table headers rely on Chromium-verified semantics; list-row links rely on weight, not underline, at rest.

## Vinta theme — 2026-10-28

User-directed visual revision: the team's Zamboanga vinta palette (#FE4800, #008735, #FEBA00, #007ED5, #2B2E32, #F8F8F8) with a modern, low-bandwidth look drawn from Apple, GOV.UK, Linear, and Stripe principles. Branch `feature/vinta-theme` (worktree `E:/side-work/hermosa-vinta-theme`). Design direction is in `ui-context.md` (Visual Direction, Vinta signature, Typography, Design Tokens).

- Haiku 5.5 researched the reference sites and built the theme in three passes; Sonnet 5.5 verified twice (CHANGES REQUIRED, then APPROVE). Root reviewed the screenshots after each pass and applied the final minors (table-safe hidden overview headers, three cards across from 768 px, spec wording).
- No copy, label, route, or domain changes. Markup hooks only: `.app-shell[data-area]`, the sail mark, the P01 hero sail, and `FigureText`. The council logo, lettering, and supplied artwork are not reproduced.
- Results: typecheck/lint clean; `npm test` 180/180; e2e 81/81 (axe on every route, no overflow at 320/360/768/1280); CSS 4.80 KB gzip (+1.75 KB), JS 134.51 KB gzip (+0.49 KB); no external requests, fonts, images, or filters. All text pairs ≥ 4.5:1 and UI/focus ≥ 3:1.
- Mobile header (non-sticky) at 320×568: 239 px guest, 214 px creative/coordinator, 258 px council.
- Integrated: `main` fast-forwarded to `3a42535` and pushed to `origin/main` on 2026-10-28. Rerun on `main` after a clean `npm ci`: typecheck/lint clean, 180/180 unit, 81/81 e2e, build 4.80 KB CSS / 134.51 KB JS gzip, `git diff --check` clean.
- Open: a person should confirm the band is not a trace of the supplied council pattern artwork and that the team may use the council palette. The hidden overview table headers and `:has()` layouts are verified in Chromium only.

## Feature 08 — 2026-10-28

Code commit `352c9d3f68641ed4db9a03693569317f84a55a1c`.

- M01 overview panel (`CouncilOverviewPanel.tsx`) above the review queue, from `councilOverview`: pending reviews (new/resubmitted/under review/profile updates/open cases/overdue), records by status, listed vs private verified, opportunities, current referrals, cumulative referral funnel, exceptions, site and source coverage. Every figure states its base and window; empty bases render "—" with "no records yet". Synthetic-data label and device-exclusion note shown. No export control.
- One `NotificationList` ("In-app example — no SMS or email is sent") on C01, C03, F01, M01, from role-scoped `noticesFor` with links each role can open. F01 shows "N items on devices, not received".
- Verifier repairs: attended stage drops completions reversed by outcome correction; cross-view e2e agreement (M01/M05/C03/M02); canonical status labels with three documented council variants; meaningful queue/draft guard tests; linked-duplicate note on the records tab; overdue from latest receipt; notice sentences for public-content changes, decline upheld, review reopened; unused `councilFunnel` removed. Root also aligned queue age with latest receipt.
- Decisions recorded in `architecture-context.md` (Feature 08–09 notes) and `ui-context.md` (council aggregate variants).

## Feature 09 — 2026-10-28

- `tests/e2e/journeys.spec.ts` (8): Mika main story from Reset (offline queue, failed send, retry → exactly one record, changes requested, coordinator correction with same reference, verify, claim, invitation, coordinator-relayed acceptance, confirm with instructions, attended; Mika never in directory; agreement across C01/C03/F02/M02/M05/M01 and M01 deltas); Jun alternate story (sign-up from opportunity, verify, list, guest finds with no private data, unlist); decline + human review; duplicate resolution; conflict discard; capacity full; direct-URL denial (guest, Site B); reload mid-decision and Reset-to-baseline.
- `tests/e2e/a11y-responsive.spec.ts` (11): axe (no serious/critical) and no overflow at 320/360/768/1280 px on every route in `routes.ts`; keyboard-only council error focus, coordinator sync/retry with `aria-live` announcement, and referral response (intake keyboard run is in `intake.spec.ts`); CSS-zoom 200% approximation; simulation notices on access, queue, notifications, reporting.
- Pre-existing tests cover cancellation cascade, withdrawal, outcome correction, conflict resubmit, and the external-request guard; the coverage map is in `DEMO.md`.
- Copy review: forbidden terms (paid, income, hired, certified, guaranteed, official, endorsed, salary, wage, job, employ) appear only as negative disclaimers; only `.invalid` email addresses; names labelled "(demo)"/"(fictional)". Collision with real people's names was not checked.
- README rewritten (what it is/is not, prerequisites, verified commands, Reset, personas, limitations). `DEMO.md` is the single demo script, corrected to match the real UI; its handoff table is intentionally empty.
- Sonnet 5.5 approved with no blocking issues; root applied its minors (directory anchor assertion, final C01 check, timing qualifier).

## Final verification — 2026-10-28 (development workstation)

Production source identical to `352c9d3`; the Feature 09 commit adds tests and documentation only.

| Check | Result |
|---|---|
| `npm ci` | PASS; 237 packages (worker) |
| Typecheck / lint | PASS (worker, verifier, root) |
| `npm test` | PASS; 180 tests in 16 files (worker, verifier, root) |
| `npm run build` | PASS; 134.02 KB gzipped JS, 3.05 KB gzipped CSS |
| `npm run test:e2e` | PASS; 81 tests in 9 files (root run on port 4193; verifier ran twice, no flakes) |
| `git diff --check` | PASS |
| Local fallback | `npm run preview` on port 4195 served local relative assets only — development workstation evidence, NOT the presenter laptop |

Integration rerun on `main` at `e9b44e7` (E:/dev-work/hermosa): `npm ci` 237 packages; typecheck and lint clean; `npm test` 180/180 (16 files); build 134.02 KB gzipped JS; `PLAYWRIGHT_PORT=4197 npm run test:e2e` 81/81; `git diff --check` clean.

Not verified: manual screen-reader pass, real browser 200% zoom, non-Chromium browsers, presenter-laptop install/build/preview, non-builder teammate rehearsal, narration timing.

## MVP completion checkpoints (Features 05–07)

- Feature 05 code: `8295749e45868733e4fc994de05933e6ef1303da`. F01/F02, assigned-site search/follow-ups, audited notes/relay, invitation claim identity choice, serial simulated send/failure/retry/conflict, coalesced corrections, current R02 transfer/receipt status. GPT-6.1 Sol source review approved after eight repairs; root independently reran coordinator Playwright: 10/10, with a fresh production build. Worker also reported 54 focused domain tests, typecheck/lint/diff checks green. Full integrated counts and complete stories are not yet verified.
- Feature 06 code: `f79dda4cecd7c04dd8e4768f2713cba297a9a259`. M01/M02/C02, separate membership/public-content decisions, immediate withdrawal and relist guard, linked history without ownership transfers, profile editing/validation, per-case resolution, and online consented F02 maintenance for accountless creatives. GPT-6.1 Sol approved after the consolidated repair batch and a final shared focus-target repair. Root reran coordinator+council/profile browser tests: 21/21. Worker ran the added missing-name/display/evidence focus regression: 1/1; type/lint/diff checks green. Manual screen-reader and full integrated verification remain outstanding.
- Feature 07 code: `d7773b2c949089ca467d967663f7911afca2b506`. M03/M04/M05/C03, manual private/nonalias verified candidates, opportunity lifecycle, material-change reconfirmation, allocation/cancellation rules, response/outcome/correction flows, and consented F02 outcome requests. GPT-6.1 Sol approved after eight source repairs, including action/case form isolation and runtime outcome validation. Root independently reran the opportunity browser suite: 7/7 with production rebuild. Worker reported 63 focused domain tests and type/lint/diff checks green. Complete from-Reset stories, aggregate reporting, and all-view checks remain Feature 09 gates.
- Root is maintaining `DEMO.md` as the role journey matrix and eventual exact-click demonstration script. Do not claim a human teammate rehearsal or manual screen-reader check has happened.

## Creative Classification Revision — 2026-10-27

User-approved choice: **Domain + free-text practice**. The attached feedback identified missing creative fields; the team selected the nine statutory domains plus a specific practice in the person's own words while Amado's detailed sub-sector list remains pending.

- Native creative-domain select uses all nine names from RA 11904 Section 3, with concise illustrative examples. No fixed sub-sector list or runtime inference from practice was added.
- Required domain and free-text practice persist through self-service/assisted drafts, correction, queue, receipt, readback, and public preview. Domain joins the allow-listed public projection and content fingerprint; domain edits wait for public-content review.
- Directory supports domain filtering/search alongside specific practice and skill filters. It reads only the public projection.
- **General location** replaces the visible **Broad area** label and explains barangay/district/general locality, never street address. Fictional Area 1/2/3 values remain; real location choices need council input.
- Schema version 4 uses the existing compatibility reset notice for older local demo data. Fictional fixtures have explicit authored domains; no real user's classification is inferred.
- Fixed route-heading focus overriding a requested intake-field focus. Known rendered intake controls receive focus; unknown or absent targets fall back to the heading.
- Canonical product/UI/spec/architecture/code-standard documentation and README reconciled with the approved revision.

Same routing: gpt-6-luna implementation, independent Sol Senior source/UI review, root integration. The later sub-sector extension uses the same flow. Sol approved after fixture classification accuracy and accessible helper/focus repairs. Domain validation, public projection/filtering, and domain-only review tests were observed red before implementation, then green.

Verified code commit: **45f9439a115b4a600c12d14ae2975b9f2035bf37**. This tracker change is documentation-only after that commit.

| Check | Result |
|---|---|
| Clean locked install | PASS; 237 packages |
| Typecheck / lint | PASS |
| Full Vitest | PASS; 129 tests in 14 files |
| Production build | PASS; 104.30 KB gzipped JS |
| Full Playwright, port 4188 | PASS; 28 tests |
| New browser regressions | All nine choices/examples; custom practice survives reload/readback/submission; domain filter; domain-error focus; unknown-focus fallback |
| Keyboard / axe | Natural keyboard journey and existing 320/360px intake/status scans pass; directory scan includes the new filter |
| Visual / runtime | Revised intake step 2, review, and directory inspected at 1280/320/360px; no overflow or browser exceptions; concise helper-copy confirmation passed |
| Network smoke / diff check | PASS; prototype-origin-only browser check and git diff --check |

Focused test attempts also caught test setup/query-assertion errors and the real route-focus issue; they were corrected before the final green run. Browser checks ran outside the Windows subprocess sandbox. No required check remains failing. Manual screen-reader testing and complete 200% zoom coverage remain unverified.

## Completed Feature 04 (before classification revision)

- Shared three-step intake for self-service and coordinator-assisted capture: names, follow-up, practice/skills/area/interests, and text work evidence with per-item public permission.
- Saved drafts restore progress and choices through reload, navigation, and persona switching. Assisted source/site/coordinator/date are actor-derived and read-only.
- Review readback with edit routes; labeled draft information-use wording; required acknowledgment separate from the default-off listing choice.
- Allow-listed live public preview using the same PublicProfileCard as P03; private name/contact/evidence stay outside that projection.
- Online council receipt, offline assisted device receipt explicitly unreceived by council, and offline self-service saved-draft guidance.
- Sequential coordinator registrations start separately. Actor-scoped draft/receipt metadata blocks cross-persona direct URLs; stale or submitted draft links show recovery guidance.
- Opportunity origin is bound to its intended creative, survives another persona's separate intake, and returns to the originating opportunity after actual submission.
- C01 shows current status, reference, next step, reason/history, assistance, and labeled example notifications.
- Corrections retain the existing record/reference and explicit listing choice, including queued delivery. Only changes-requested records enter correction intake.
- Declined creatives can open one human-review case and see the waiting request after reload; no council decision interface was added.
- Structured validation rejects blank/whitespace skills, work descriptions, and own-channel labels. Error actions focus the field or open its saved step without breaking hash routing.
- Schema version 3 persistence, README, architecture, code standards, and regression coverage updated.

## Review and Routing

Same setup as the previous iteration: the exposed gpt-6-luna implementer and independent sol_senior verifier. The user's original requested “6.1 Luna” name was unavailable and that substitution was previously disclosed. Work was isolated on feature/intake-application-status. Root owns scope, documentation, verification, integration, and publication.

Sol Senior approved Feature 04 after repairs to validation, correction/privacy handling, draft/receipt ownership, opportunity-origin ownership, direct correction/draft guards, and error-summary focus. The final focus repair received a separate approval. Desktop/mobile UI review found no blocking clipping or readability issue.

Domain TDD evidence: whitespace validation and correction listing-choice regressions were observed failing before fixes and then passed. Browser journeys exposed real typing, step-routing, and hash-router focus issues. Do not claim every UI line was written test-first.

## Feature 04 Verification — 2026-10-27 (before classification revision)

Verified code commit: bc30efe25adb85a506e64486870e500aadc93c63. This tracker update is documentation-only after that commit.

| Check | Result |
|---|---|
| npm ci --no-audit --no-fund | PASS; 237 locked packages in fresh worktree |
| npm run typecheck | PASS |
| npm run lint | PASS, including final browser-test update |
| npm test | PASS; 125 tests in 14 files |
| npm run build | PASS; 104.48 KB gzipped JS, also rebuilt by browser suite |
| PLAYWRIGHT_PORT=4188 npm run test:e2e | PASS; 25 tests |
| Intake browser journeys | Eight tests: draft/receipt/reload, correction, human review, assisted/offline/persona isolation, actual opportunity return, narrow accessibility, natural keyboard completion, and C01 state variants |
| Axe / responsive | No serious/critical violations on R01 steps, R02, C01 draft/received/correction/declined-review at 320/360px; prior public/access scans retained |
| Desktop/mobile screenshots | R01/R02/C01 inspected at 1280/320/360px; no overflow or browser exceptions |
| Keyboard | Natural Tab traversal, text entry, Enter/Space activation, summary focus/recovery, acknowledgment and successful intake submission |
| External request smoke | PASS; existing prototype-origin-only browser check |
| git diff --check | PASS |
| Local development preview | Vite on port 4190 used for screenshots; owned preview process stopped afterward |

The first full browser run passed 24/25: the old Feature 03 return-context test still expected placeholder copy/link text. It was updated to the implemented intake while retaining assistance and malicious-return-URL assertions; the full rerun passed 25/25. No failing required check remains. Port 4188 avoided an unrelated server on 4173.

## Remaining Boundaries and Accepted Gaps

- No production backend/auth, real credentials/messages, official endorsement, live integrations, or personal-data collection.
- No site deployment/hosting resource; GitHub is source hosting only.
- Mobile navigation (below 900 px) moves behind a Menu disclosure button in the modern v2 revision (2026-10-28), replacing the earlier accepted wrapping links.
- Store run has browser coverage rather than a dedicated unit suite.
- Previously accepted domain minors (creative edits clearing updateReason; reverting pending content leaving updatePending; missing explicit tests for non-confirmed recordInstructions refusal and updateReason clearing on approval) were partly addressed by Feature 06's pending-review rules but were not re-audited.
- Human handoffs still open: manual screen-reader spot check, real browser 200% zoom (only a CSS-zoom approximation is automated), non-Chromium browsers, presenter-laptop install/build/preview, and a non-builder teammate rehearsal recorded in the `DEMO.md` handoff table.
- Team decision pending: invitations/offers are refused once confirmed places are full (recorded in `architecture-context.md`). The claim form pre-fills a fictional `INV-DEMO-DANI` code that presenters replace, as `DEMO.md` explains.
- Minor verifier notes not acted on: two notices for one outcome correction (case resolved + outcome corrected); notice links use full sentences, some identical; overview tables stay two-column below 640 px (no overflow).
- Detailed sub-sector taxonomy, eligibility evidence, information-use wording, guidance sources, and real contact routes require council confirmation; the nine statutory domain names are established, and demo examples remain labeled.

## Repository / Integration

Public application source repository: https://github.com/Smiling-Owl/creative-connect-zamboanga . Visibility was changed to public at the user's request. The public Smiling-Owl/hermosa research repository is separate.

Existing history is preserved. Integration targets main in E:/dev-work/hermosa. Root checks clean status, fast-forwards the iteration, pushes origin/main, and compares the local/remote hashes. Workers do not merge, push, or deploy.

## Next Recommended Action

1. On the presenter laptop: follow the `DEMO.md` presenter checklist (`npm ci`, `npm run build`, `npm run preview`), then have a teammate who did not build the app run both stories and fill in the handoff table.
2. Do a manual screen-reader spot check and a real 200% zoom check, and record the results here.

Open questions: next-phase priority and timing, team ownership across phases, reviewer/early-user hosting/access, approved guidance/contact routes, whether presentation collateral is required, and the full-capacity invitation rule. These do not block the current fictional prototype.
