# Sites client-review preparation

Requested on 2026-11-05: refine the existing MVP and save a Sites version for review **without deploying it**. The scope preserves the React/Vite application, existing role journeys, fictional data, privacy rules, and tests.

## Source and hosting boundaries

- Application editing checkout: `E:/side-work/hermosa-vinta-theme`, branch `feature/vinta-modern`. On 2026-11-06 the user authorized fast-forwarding the verified refinements (`dbd0423b673f3c0e8c70c71d97a37464c824083b`) into `main` and pushing to the existing GitHub repository. This supersedes the earlier no-GitHub-push boundary for the preparation task; Sites deployment remains unauthorized.
- Sites checkout: `E:/side-work/sites/creative-connect-client-review`. It contains a copy of the reviewed source, a Sites-owned source repository, and `.openai/hosting.json` declaring `static.directory: dist`.
- Site: **JUNTO — Vinta Client Review**, project ID `appgprj_6aec85fad8688191957bba5d8a6432a4`. The same Site was renamed to reflect the existing brand. It was created private and remains unpublished.
- Saved version **1**, ID `appgprj_6aec85fad8688191957bba5d8a6432a4~appgver_0b788d4a20488191ab549abcfd2af896`, uses Sites source commit `8f65bfcbebd051137adee3602c0a9972962caecc`. The archive was accepted; no deployment was requested or created. This result was recorded in the application checkout after saving, so the saved snapshot's documentation still describes preparation in progress. Version 1 used a stale pre-theme baseline and is superseded by the Vinta/JUNTO correction; do not use it for the client review.
- No database, uploads, connectors, real authentication, or external messaging are added. The existing build uses relative assets and hash routing.

## Vinta / JUNTO correction

The current application baseline is `e003e3820f5d69301dcac45d7ede8b78ce22b2ef` from main. Preserve the modern Vinta palette, typography, dark hero, phone menu, branded JUNTO logo/favicon, and the Apple/GOV.UK/Linear/Stripe principles in `context/ui-context.md`. Only the reviewed plain-language and browser-local disclosure changes were carried forward. No deployment is authorized.

Corrected **version 2** is saved, with ID `appgprj_6aec85fad8688191957bba5d8a6432a4~appgver_f430df542e0081918a9ca0a029d5f33e` and Sites source SHA `adc3148d6124e6ad41cc9f40fd950eb61f701690`. Its archive includes the JUNTO assets and Vinta styles; the native save returned no deployment ID. Use this version for subsequent review/publication. This result was recorded after saving, so the saved source documentation still describes the correction as in progress.

## Review and later updates

Use the local preview and `DEMO.md` to review the two stories. A saved Sites version is not a deployed website and does not itself provide a live client demo URL.

For future refinements, make the application changes in the application checkout, verify them, and synchronize the reviewed files into the Sites checkout while preserving its `.git` and `.openai/hosting.json`. The Sites workflow builds and packages that checkout, pushes its exact source to the Sites repository, and saves a matching version. Do not treat the Sites repository and the GitHub remote as automatically synchronized.

Publication is a separate next action. Before sharing a published version, verify its actual visitor access on a separate browser or device. Keep the local preview as the meeting fallback. Every browser has its own fictional state; publishing does not make one participant's actions appear on another participant's device. Switching between localhost and a hosted origin also starts a separate saved demo copy.

Only fictional information should be entered. Manual screen-reader testing, real browser 200% zoom, and a rehearsal on the actual presenter laptop remain explicit human handoffs.
