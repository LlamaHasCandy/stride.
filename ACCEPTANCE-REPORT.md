# Stride selected acceptance report - 2026-11-18

Version remains **0.6.1**. This is a local, unreleased acceptance build. No commit, push, publication or personal profile reset occurred. Existing release packages and user artwork are preserved.

## Implemented in this continuation

- Use the supplied dark/light Lens PNGs through the central icon registry, embedded byte-for-byte; root PNG/ICO files and the application logo are unchanged.
- Synchronize the source WebView's visibility and viewport before capture; accept the current main document after DOMContentLoaded while rejecting superseded navigation callbacks.
- Match provider route restrictions in both Rust and the asynchronous upload helper. Block settings/sign-in routes and stop question entry/submission after an unsupported route change.
- Treat desktop Lens results as owned transient sidecar pages. Exclude them from normal tabs, tab shortcuts, recently closed entries and session restore; release them with their source. Keep normal provider-tab fallback on narrow windows.
- Add automatic visible-page screenshots to existing Lens settings. Region capture stays the default; review remains independent. With automatic capture and review off, the user's Lens click captures/sends the visible page. Never capture the desktop or run background captures.
- Clarify review/search guidance and provider error states. Opt-in local diagnostics record stages and geometry, without images, credentials, cookies or request tokens.
- Add synthetic production CSV/DPAPI and actual Windows verification/form probes, MV3 execution/restart probes, updated native UI/restart tests and convenient CMD launchers that save reports in the project root.
- Refuse existing package output/archive/checksum destinations; hash compiled assets/theme inputs and freeze acceptance binaries before tests.

## Verified evidence

| Check | Exact result | Scope |
| --- | --- | --- |
| Current Rust suite after sidecar/preferences/readiness additions | 95 run; 94 passed, 1 failed; 0 filtered | Failure remains managed-token DPAPI error 2; normal-account production crypto tests below passed. |
| Chromium UI/adapter suite | 304 passed at 1280x850, 640x450 and 1920x1080 requested sizes | Recorded bridge; does not prove native operations or live provider delivery. |
| Production CSV/vault import | 11 passed on normal Windows | Actual parser, worker, DPAPI storage, backup, duplicate counts, cancellation, notes/folder preservation and persistence; no native picker test. |
| Native UI and restart before latest follow-up | 93 initial + 9 restart passed | Real WebView2 themes/wallpaper/favorites/search persistence and native source-pixel captures in horizontal/vertical layouts. |
| Windows verification and vault-to-form | 15 passed on normal Windows | First prompt denied, second approved, no submission on fill, explicit capture/save, origin change and persistence. Separate from the full browser prompt UI. |
| Native MV3 fixture | 8 install + 13 restart passed | Content scripts, storage, worker messaging, options, disable/re-enable/remove and scoped isolation. |
| Source icon and packages | Static architecture/resource/hash checks passed | Original application ICO retained; both Windows architectures compiled. Physical ARM64 execution unverified. |

The native results above span separate original and targeted runs, not one retroactively rewritten all-pass report. The main tested executable was `92891ad86ad67dac6864804f05b2ed00a9aa3e3df4b07c6a6d1073ead67de007`. The automatic-capture/sidecar candidate is newer and requires the focused follow-up. Original failures and reports are retained under the evidence directory.

## Live Lens status

The user observed a successful first Google Lens search from a new tab. The subsequent website attempt did not upload and a provider tab appeared. The preserved report is `google-manual-first/report.json`. This is **not** a full live-provider pass. The sidecar, automatic capture, readiness, review UX and diagnostic follow-up is implemented and built; current native/live retest results must be recorded before declaring it accepted.

ChatGPT, Claude, Grok, Gemini and Bing live delivery are not verified by the local adapter tests. Sign-in, provider changes, anti-bot checks and network errors remain real compatibility limits. No protected flows were bypassed. Google controls availability of its AI overview.

## Remaining acceptance and product limits

- Latest native UI/restart and signed-out Google website/repeated-search test.
- Full product save/update/account-selection UI and native import picker/onboarding journeys with synthetic credentials.
- Live AI provider delivery and preservation of actual provider drafts, where accessible without using personal credentials.
- Full physical DPI/split/narrow-window matrix and ARM64 execution. Performance/resource benchmarks were not part of this selected continuation.
- Chrome Web Store direct installation, action popups/badges and automatic extension updates remain unsupported/unimplemented; the working unpacked APIs are not Chrome equivalence.

Release readiness remains pending this coverage and user acceptance. Do not advance the version or publish automatically.

## Evidence and recovery

Evidence: `validation/overhaul-unreleased/acceptance-20261118-110332-75315e`. `LATEST-ACCEPTANCE.json` identifies the current x64 test candidate by hash. Package snapshots use unique directories; none replaces an older package.

Verified recovery checkpoints include the 135-file initial continuation backup, two-file Lens ordering and route checkpoints, and the 139-file follow-up backup `build-tools/lens-followup-recovery-20261118-124503-4b3dd1`. These contain source/scripts/assets/documentation only, not personal profiles. Full modified-file hashes are in `changed-files.json` in the evidence directory.
