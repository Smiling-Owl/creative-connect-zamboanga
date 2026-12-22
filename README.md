# JUNTO — Creative Connect Zamboanga

A pilot-readiness full-stack modular monolith for community-assisted creative onboarding, directory discovery, council review, and opportunity referrals.

**This is not an official council website.** All seeded people, sites, providers, contact routes, opportunities, and outcomes in local/demo environments are fictional (`.invalid` emails). Official council wording, sub-sector lists, guidance sources, and contact routes remain pending council approval.

## Architecture (`refactor/structure`)

The repository migrated from the browser-only React prototype (preserved on `backup/react-prototype-2026-12-20`) to a **Svelte 5 + Rust + PostgreSQL 16** full-stack architecture:

- `apps/api/` — Rust backend (`axum 0.8`, `sqlx 0.8`, `tokio`, `utoipa`, `argon2`, `#![forbid(unsafe_code)]`) with SQLx migrations (`apps/api/migrations/`), HttpOnly revocable sessions, role/site authorization policy, transactional state machines with row-level opportunity capacity locking, `Idempotency-Key` offline sync replay, and append-only `audit_events`.
- `apps/web/` — Svelte 5 + Vite + TypeScript SPA/PWA preserving the Vinta design system (`tokens.css`, `base.css`), WCAG 2.2 AA accessibility, clean URL routing, encrypted coordinator offline queue (IndexedDB + Web Crypto `AES-GCM`), and a static-shell-only Service Worker that explicitly skips `/api/`.
- `docker-compose.yml` — Local PostgreSQL 16 service for development and integration testing.

## Prerequisites

- **Docker** (for local PostgreSQL 16 via `docker compose`)
- **Rust** stable toolchain (`cargo`, `rustfmt`, `clippy`)
- **Node.js 22+** and **npm**

## Local Development

1. Start PostgreSQL 16:
   ```sh
   docker compose up -d
   ```

2. Seed fictional baseline sites, demo accounts, assisted record + claim token, and sample opportunities (idempotent):
   ```sh
   cargo run --manifest-path apps/api/Cargo.toml --bin seed
   ```

3. Start the Rust API (`http://127.0.0.1:8080`, OpenAPI at `/api/v1/openapi.json`):
   ```sh
   cargo run --manifest-path apps/api/Cargo.toml --bin junto-api
   ```

4. Install web dependencies and start the Svelte 5 dev server (`http://localhost:5173`, proxying `/api` to `127.0.0.1:8080`):
   ```sh
   npm --prefix apps/web ci
   npm --prefix apps/web run dev
   ```

## Seeded Fictional Accounts (Local Dev Only)

All seeded accounts are fictional adults using `.invalid` emails and the local development password **`junto-demo-password-2026`**:

| Email | Role | Notes |
|---|---|---|
| `jun@demo.invalid` | `creative` | Jun Reyes (fictional) — verified, opted-in, public-content-approved (`CCZ-DEMO-0001`, listed in directory) |
| `rhea@demo.invalid` | `creative` | Rhea Santos (fictional) — `received`, not opted-in (`CCZ-DEMO-0002`, private) |
| `coord-a@demo.invalid` | `coordinator` | Mateo Cruz (fictional) — assigned to Demo Site A (`SITE-A`) |
| `coord-b@demo.invalid` | `coordinator` | Carla Dizon (fictional) — assigned to Demo Site B (`SITE-B`) |
| `council@demo.invalid` | `council` | Elena Navarro (fictional) — council reviewer & opportunity manager |

Mika's unlinked assisted record (`CCZ-DEMO-0003`, verified, private) can be claimed on `/access` using the demo claim token **`junto-demo-claim-mika-0001`**.

## Verification & CI Checks

GitHub Actions runs both `.github/workflows/check.yml` (on pushes) and `.github/workflows/ci.yml` (on PRs/pushes to `main`):

- **Rust API (`apps/api/`)** against PostgreSQL 16:
  ```sh
  cargo fmt --manifest-path apps/api/Cargo.toml --check
  cargo clippy --manifest-path apps/api/Cargo.toml --all-targets -- -D warnings
  DATABASE_URL=postgres://junto:junto_dev_password@localhost:5432/junto_dev cargo test --manifest-path apps/api/Cargo.toml
  ```
- **Svelte Web (`apps/web/`)**:
  ```sh
  npm --prefix apps/web run check
  npm --prefix apps/web test
  npm --prefix apps/web run build
  ```
- **Full-Stack E2E & Accessibility (`apps/web/e2e/`)** (with seeded `junto-api` running on `127.0.0.1:8080`):
  ```sh
  npx --prefix apps/web playwright install chromium
  npm --prefix apps/web run test:e2e
  ```

## Milestone 2 Pilot Capabilities

- **Protected Evidence Uploads**: `POST /api/v1/uploads` validates magic bytes (`JPEG`/`PNG`/`WebP`/`PDF`, max 5 MiB), strips image EXIF/XMP/text metadata in pure Rust, and stores objects in local storage (default) or S3/R2/MinIO (SigV4 presigned URLs).
- **Durable Background Jobs & Notifiers**: PostgreSQL `FOR UPDATE SKIP LOCKED` queue (`jobs` table) with exponential backoff and `dead_letter` handling, supporting `noop` (default in dev/CI), `resend` (email), and `semaphore` (PH SMS).
- **Audited Council CSV Exports**: `GET /api/v1/council/export/records.csv` and `/referrals.csv` neutralize spreadsheet formula injection, exclude internal notes, and record every export in `audit_events`.
- **Security Hardening & Production Packaging**: HTTP security headers middleware, per-client sliding-window auth rate limiting (`AUTH_RATE_LIMIT_PER_MIN`), multi-stage `apps/api/Dockerfile` & `apps/web/Dockerfile` (`nginx.conf`), `docker-compose.prod.yml`, and `scripts/backup-postgres.sh` / `scripts/verify-restore.sh`.
- **Staff Admin, Password Reset, & Upload Takedown (Milestone 3A)**: Council site/staff management (`/council/admin`), staff invitations (`/access` Staff invite tab), remote device-session revocation, real password reset (`/access/recover` with zero email enumeration), daily scheduled overdue/refresh digests, and audited upload takedowns (`POST /api/v1/council/uploads/{id}/takedown`).
- **RA 10173 Privacy, Guidance CMS, & Contract CI (Milestones 3C–3D)**: Creative DSAR JSON export (`GET /api/v1/records/me/export`), audited withdrawal anonymization (`POST /api/v1/council/records/{id}/anonymize`), Postgres-backed Council Guidance CMS (`/council/guidance`), exception-path Playwright E2E suite (`apps/web/e2e/exceptions.spec.ts`), and automated OpenAPI TypeScript typegen verification (`dump_openapi` + `openapi-typescript`).
- **Observability, Job Retry, & Production Deployment Templates (Milestone 3B)**: Prometheus `/metrics` exposition (with optional `METRICS_BEARER_TOKEN` auth), env-gated PII-free `SENTRY_DSN` error hook, dead-letter job retry (`POST /api/v1/council/jobs/{id}/retry` + `M01` UI), `fly.toml`, `deploy/Caddyfile`, `deploy/.env.prod.example`, and full API + Web Docker builds in CI.
- **Pre-Launch Hardening & Admin Bootstrap (Milestone 4)**: Idempotent `bootstrap_admin` CLI (`ADMIN_EMAIL`, `ADMIN_PASSWORD`, optional `INITIAL_SITE_*`, packaged at `/usr/local/bin/bootstrap_admin` in `apps/api/Dockerfile`, zero demo data), configurable `council_inquiry_route` (`service_settings` table + `GET/PATCH /api/v1/council/settings` + live public directory projection), `Origin` CSRF guard middleware on mutating requests (`CORS_ORIGIN`), and automated `cargo audit` + `npm audit --omit=dev --audit-level=high` CI gates.

## Boundaries & Current Scope

- Verification confirms council membership checks; it is not a quality rating, certification, or guarantee of work.
- Opportunity outcomes record support received, never paid work or income.
- Notifications are in-app examples derived from `audit_events` — no SMS or email is sent in Milestone 1.
- Never enter real personal data, real credentials, or official council branding into local/demo environments.

## Documentation

- `AGENTS.md`: agent and repository conventions.
- `context/`: authoritative product scope, architecture, UI rules, code standards, feature specs, and progress tracker.
- `DEMO.md` & `SITES.md`: historical demonstration script and review-site notes.
