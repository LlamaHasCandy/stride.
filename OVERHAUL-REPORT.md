# Stride overhaul handoff — unreleased, version 0.6.1

This work implements the authorized overhaul toward the proposed 0.6.1.2 scope. **The application version remains 0.6.1. Nothing was published or committed, and previous release packages and personal browser data were preserved.** This is a development handoff, not release-candidate acceptance.

## Implemented changes

| Area | Changes | Verification boundary |
| --- | --- | --- |
| Data integrity | Preserve omitted password notes; keep folders/notes during captured-account updates; report actual bookmark additions/duplicates/skips; remove duplicate onboarding bookmark picker | Rust and Chromium regression tests |
| Downloads | Distinct in-progress, paused, completed, cancelled, interrupted and failed states; sleeping guard counts actual active transfers; completed-file Open/Show in Folder actions use Rust-recorded IDs and checked paths | Rust classification/path checks and recorded-bridge DOM tests; actual OS file actions still need acceptance |
| Password imports | Rust-owned CSV preview, metadata-only review, opaque approval token, expiry, cancellation, verified encrypted backup, transactional insert and accurate results; cancelled native picker is not an error | Parser/worker/vault regression tests; end-to-end native chooser/onboarding/restart still needed |
| Password integration | Opt-in per-profile save/update consent and account selection; HTTPS top-level isolated-world helper; exact-origin/form-action checks; Windows verification before vault fill; no Stride form submission; no private-session vault access | Native isolated-world form test passed separately from native DPAPI vault test; full combined browser/authentication journey still needed |
| Lens lifecycle | Frozen source tab/URL/viewport/document epoch; native navigation-ID tracking; reject old callbacks; reuse results view; scoped popup routing during upload; replace/retry/cancel; retain failed image briefly for retry; visible progress and truthful attachment status | Rust lifecycle tests, Chromium crop/adapter tests and normal-session native CDP capture; live provider acceptance still needed |
| Lens drafts | Keep a ready same-provider AI composer rather than navigating it away; preserve unsent text/attachments; distinguish conversation images from composer attachments | Synthetic adapter regression tests; live sites remain compatibility-sensitive |
| New-tab editor | Wider responsive editor, five categories, large live preview, explicit Apply/Cancel, dirty-dismissal confirmation, gradient pickers/hex/angle, layout examples, blur/dimming, recent backgrounds, bright-solid text contrast | Chromium tests and screenshots; physical scaling/restart acceptance still needed |
| Browser themes | Midnight, Frost, Ocean, Orchid and Graphite; per-profile custom theme edit/save/rename/delete; semantic surfaces/text/borders; contrast validation; independent accent and wallpaper; startup palette and system appearance support | Rust and Chromium tests; final native restart/system-change acceptance still needed |
| Settings and polish | One responsive navigation for existing routes; section search; accessible controls; About version comes from Rust's Cargo version; tab/palette/toolbar refinements; unchanged tab collections retain their DOM | Chromium regression tests; shell benchmark recorded |
| Extensions | Retained reviewed unpacked installation; richer metadata and permissions; toolbar menu; per-profile pinned management shortcuts; native-ID options actions; runtime/unrecognized entries read-only; block native messaging/debugger declarations | Normal Windows native install/enumerate/disable/remove/isolation test passed; UI dispatch tests passed; broader APIs/restart/popups not verified |
| Icon preparation | Shared registry for existing browser/avatar/caption SVG paths; accessible button labels; 0.7.0 inventory; existing custom branding preserved | DOM tests and static executable/window-icon comparisons |

The Rust/Winit/Wry/WebView2 architecture remains intact. The trusted shell still uses embedded HTML, CSS and vanilla JavaScript. The browser engine, profile catalog and encrypted vault were extended rather than replaced. No duplicate settings application or second password database was added.

## Confirmed bugs fixed in code

1. Editing a credential could erase imported notes when the UI omitted them.
2. Captured matching-account updates could lose their organization unless preserved explicitly.
3. HTML bookmark import reported parsed rows instead of actual additions.
4. Onboarding exposed a duplicate bookmarks HTML picker.
5. Download interruption/cancellation states could keep the sleeping-tab download guard active incorrectly.
6. Password CSV import lacked a native review/approval/cancellation lifecycle and reliable final counts.
7. Known runtime password-manager URLs led to unsupported browser-internal settings pages; Stride-owned navigation now routes to its own manager and native autosave stays disabled. The original popup scenario still needs a full native reproduction test.
8. Lens discarded its retry image too early, reused stale capture geometry and allowed old asynchronous results to interfere with newer work.
9. Results-window popup handling could create redundant provider tabs; current in-flight Lens navigation is routed into its result target.
10. A previous navigation completion could affect a new search in a reused result view; native IDs and document epochs now scope those callbacks.
11. Reopening an AI provider could discard an unsent composer, and historical conversation images could be mistaken for an unsent attachment.
12. The customization panel was cramped and its wording contradicted Apply/Cancel behavior.
13. A global `aside` CSS rule hid the new editor's preview; it now targets the browser sidebar.
14. Restoring new-tab defaults incorrectly cleared the draft's dirty state; bright solid backgrounds also needed readable foreground text.
15. Settings had duplicate horizontal navigation; About lacked an authoritative version display.
16. Status/theme updates rebuilt unchanged tab DOM unnecessarily.
17. The editor preview applied dimming twice, and solid-background text contrast ignored dimming; a failing-before/passing-after renderer regression now covers these.

The extension probe's initial three failures were **test defects**, not an established browser isolation defect: it assumed a fresh profile had zero extensions. WebView2 supplied two runtime components. Ordered checks for the synthetic extension's actual ID passed afterward. Earlier failing evidence is preserved.

## Evidence and limitations

`VALIDATION.md` is the authoritative test ledger. Normal-account native results supplied by the user are retained with their executable hashes. They establish the isolated-world mechanism, DPAPI vault operations, cookie/private-context isolation and the tested extension APIs on x64; they do not establish a complete final-build browser acceptance run.

The managed session's DPAPI test returns Windows error 2. The unfiltered run and its failure are retained; filtered regression runs explicitly identify the one excluded test. The user's normal-session DPAPI roundtrip and six vault checks passed. No encryption or authentication fallback was weakened to make managed tests pass.

The offline shell-only benchmark used 30 synthetic tabs and five runs of 500 status publications. Recorded medians were about **3,317 ms for the preserved baseline and 460 ms for the measured updated shell**; tab-strip replacements dropped from 2,500 to zero. This does not measure website speed, browser startup, WebView2 memory, energy use or low-RAM competitiveness. Exact runs and source artifacts are in `validation/overhaul-unreleased/shell-benchmark.json`.

## Incomplete or still requiring acceptance

- Actual Windows Hello/PIN consent and cancellation in the full vault-to-website save/fill UI flow; autofill remains off until enabled by the user.
- Native onboarding/later CSV import, duplicate-only and malformed import feedback, cancellation, restart persistence and backup recovery as complete user journeys.
- Live Google Lens, Bing, ChatGPT, Claude, Grok and Gemini attachment/search behavior. DOM attachment acknowledgement is not proof of server receipt. Provider login and markup changes can require a manual retry/upload.
- Native repeated Lens searches, cancellation, split-view crop accuracy and physical DPI changes using the final build. CDP capture passed in the normal session; the native CapturePreview fallback has not been independently accepted there.
- Final desktop theme/editor persistence, Windows appearance changes, unsaved-editor navigation behavior, keyboard/focus and low-height layout acceptance. Editor close/Escape/backdrop guard against discarding drafts; native navigation/closing journeys need review.
- Native extension menu/options actions and persistence after restart; content scripts, `chrome.storage`, service workers and other Chrome APIs need separate harmless-extension tests. A manifest declaration alone is not an execution test.
- Chrome Web Store direct installation, action popups/events/badges and automatic extension updates are not implemented. No supported/authorized WebView2 installation mechanism was established. See the architectural recommendation below.
- Physical Windows ARM64 execution and native browser performance benchmarks (startup, idle, five/ten real tabs, media/download guards and leaks).
- User-designed 0.7.0 artwork replacements have intentionally not been produced.

**Release-candidate readiness: not yet accepted.** Compilation and the recorded component tests are insufficient for final security, provider and end-to-end acceptance. No version advance or publication should occur until that scope is accepted.

## Builds, recovery and related documents

The current evidence/build directory is linked from `validation/overhaul-unreleased/LATEST-HANDOFF.txt`. Its manifest lists architecture, version, executable hashes and static icon checks. These are local development binaries compiled in release mode, not new release packages or an updated installer.

Commands:

```powershell
& scripts/cargo-msvc.cmd x64 build --offline --locked --release --target x86_64-pc-windows-msvc --bin stride-browser
& scripts/cargo-msvc.cmd x64_arm64 build --offline --locked --release --target aarch64-pc-windows-msvc --bin stride-browser
```

Verified recovery copies:

- Original implementation baseline: `build-tools/overhaul-baseline-20261117-174234`.
- Resume checkpoint: `build-tools/overhaul-recovery-20261118-102025-a9028a9c`, with 129 hash-verified source/asset/script/documentation files. No personal profiles were opened for that backup.

All application-source modifications and new files are enumerated in `OVERHAUL-FILES.md` and the current evidence directory's `source-changes.json`. Generated test stores/logs/build objects remain under `build-tools`, `validation/overhaul-unreleased` and `target`; none is a personal browser profile.

- [Security design and acceptance](SECURITY-INTEGRATION.md)
- [Extension compatibility and architecture recommendation](EXTENSIONS-COMPATIBILITY.md)
- [User artwork inventory for 0.7.0](ICONS-0.7.0.md)
- [Running development checkpoints](OVERHAUL-STATUS.md)

Keep Wry/WebView2 for this update. If Chrome-equivalent store/action UI becomes mandatory, assess a separate Chromium/CEF proposal with Windows ARM64, security-update maintenance, package verification, licensing and distribution costs. An engine switch alone does not grant store distribution rights; none was made here.


### Verified native security and extension acceptance - 2026-11-18
The targeted normal-account retest at build-tools/release-acceptance-10e6ef357041438d9aad9d01deba58cb passed all selected checks: extension install 8/8, extension restart 13/13, Windows verification/vault-to-form 15/15. The user confirmed actual cancellation of the first Windows prompt and approval of the second. Denial left the form empty; approval filled the synthetic username/password in the isolated HTTPS form without submitting; explicit submission/capture and persistence passed. No authentication bypass or encryption fallback was used. Original failed first-run reports remain preserved.

Verified extension scope is the harmless local MV3 fixture: content scripts, runtime messaging to a service worker, chrome.storage.local with a persistent marker across application restart, options-page execution in its own extension origin, enable/disable/removal and profile/private fixture isolation. This does not establish Chrome Web Store installation, browser action popups/badges/activeTab, all extension APIs or physical ARM64 execution. The failure was resolved by leaving an extension's options document before disabling it; the original navigation failure is not hidden.

Together with the earlier normal-account CSV 11/11 and native UI 93+9 checks, these provide 149 scoped native passes across separate recorded runs. The exact main executable tested for those components was 92891ad86ad67dac6864804f05b2ed00a9aa3e3df4b07c6a6d1073ead67de007; extension retest executable 194e295a72ca3889955886ea9f579127676855f7ce2f4008221b76200e069d43. Later sidecar/automatic-capture changes require their own UI/live acceptance. Full browser password prompt/account-selection journeys, native picker imports and other live Lens providers remain separate manual coverage.
