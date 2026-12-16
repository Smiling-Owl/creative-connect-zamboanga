# Development Pipeline

The project is a long-term product; the current phase is the browser-only prototype. This document defines how changes move from a task to integrated `main` and how later phases are gated. CI automation lives in `.github/workflows/ci.yml`.

## CI Gate

`.github/workflows/ci.yml` runs on every pull request to `main`, every push to `main`, and manual dispatch. Two parallel jobs must pass:

- **Checks:** `npm ci`, `npm run typecheck`, `npm run lint`, `npm test`, `npm run build`.
- **Browser tests:** `npm ci`, `npx playwright install --with-deps chromium`, `npm run test:e2e` (which builds and serves `dist/` via Playwright's webServer), with `test-results/` uploaded on failure.

CI is a required verification layer, not a replacement for human review, acceptance criteria, or phase-specific checks. Do not weaken or skip a check to make a change pass; fix the cause or escalate.

## Branch and Change Flow

1. Start work from current `main` on a short-lived branch or isolated worktree (one actively editing worker per checkout).
2. Keep the change scoped to the assigned task/specification; preserve unrelated work.
3. Run the relevant local verification commands before opening or updating a pull request; report failures and unresolved risks honestly.
4. Open a pull request to `main` with the task/specification reference, summary, verification evidence, and any assumptions or follow-ups. Non-trivial work receives independent review before merge.
5. Merge only when CI is green, review is complete, and the orchestrator/authorized owner approves the merge. Workers do not merge independently.
6. Record material state and handoffs in `context/progress-tracker.md` as directed by the orchestrator; avoid concurrent edits to it.

`main` branch protection is enabled (2026-12-16): both CI checks are required with strict up-to-date branches, pull requests are required with 0 required approvals (so a sole maintainer can merge after checks while still requiring a PR), linear history is required, force pushes and deletions are disabled, conversation resolution is required, and admins are enforced.

## Verification Expectations

- Local commands and current recorded results are in `context/code-standards.md`.
- CI runs on Ubuntu with Node 22 and desktop Chromium. Platform-specific or manual checks (for example presenter-laptop rehearsal, screen reader, real 200% zoom, non-Chromium browsers) remain explicit handoffs.
- A historical passing result is not current-session evidence; rerun relevant checks for the change.
- For UI changes, also verify affected views at 320 px and desktop width, keyboard operation, and the accessibility scan.

## Release and Phase Gates

- The current prototype phase ships as a static `dist/` build served locally with `npm run preview`; publishing or deploying requires explicit team authorization.
- A release or phase handoff requires: CI green, phase acceptance criteria/Definition of Done satisfied, updated context/progress records, and explicit approval to publish.
- Later phases (pilot readiness, operational pilot, ongoing product) must pass the phase gates in `context/project-overview.md`. Do not treat the long-term roadmap as authorization to add a backend, real data, authentication, integrations, or production operations.
- Version tags and release notes are created only for approved milestones, not automatically for every merge.

## Pipeline Evolution

Improvements to the pipeline (additional platforms/browsers, dependency automation, deployment previews, coverage reporting, or production release jobs) require the same review and approval as product changes and must stay consistent with the approved phase. Do not add publishing, hosting, or secret-dependent jobs without explicit authorization.
