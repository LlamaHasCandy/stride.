# Unreleased overhaul validation — 2026-11-18

Version is **0.6.1**. No release was published. This ledger supersedes earlier totals for the current handoff while preserving their historical reports below.

Current artifacts: `validation/overhaul-unreleased/handoff-20261118-103653-4ef442`. Input hashes accompany each final UI run; build logs, PE/icon checks, executable hashes and a source-change inventory are included. Earlier development logs/binaries and all user-supplied native reports remain preserved separately.

## Automated results

| Check | Exact result | Limit |
| --- | --- | --- |
| Full x64 Rust suite, offline/locked through MSVC wrapper | **90 run: 89 passed, 1 failed, 0 filtered** | `profile::tests::encrypted_credential_roundtrip` returns Windows error 2 under the managed token; failure retained, not hidden |
| Earlier explicitly filtered regression run | 89 passed, 0 failed, 1 filtered | Not the final full-suite result |
| Chromium UI, requested 640×450 window | **287 passed**; actual viewport 624×299, scale 1 | Real shell DOM with a recorded Rust bridge, not native browser acceptance |
| Chromium UI, requested 900×850 window | **287 passed**; actual viewport 884×699, scale 1 | Same boundary |
| Chromium UI, requested 1280×850 window | **287 passed**; actual viewport 1264×699, scale 1 | Same boundary |
| Chromium UI, requested 1920×1080 window | **287 passed**; actual viewport 1904×929, scale 1 | Same boundary |
| Preview-dimming regression | Failed before the CSS correction; passed afterward | Confirms the duplicate rendering layer was removed; solid foreground also tested at 85% dimming |
| Profile chooser DOM, prior verified runs | 8 passed at 440 and 780 requested widths | Chooser source/artwork unchanged since those runs |
| Local password checker DOM, prior verified run | 14 passed | Includes zero test/generation network requests, CSP rejection, no native bridge and clearing; not a security audit |
| Windows x64 release-mode build | Passed, version 0.6.1 | Compilation/static checks; final browser GUI acceptance remains pending |
| Windows ARM64 release-mode build | Passed, version 0.6.1 | Cross-compiled; not executed on ARM64 hardware |
| PE architecture/icon resources | x64 `0x8664`, ARM64 `0xAA64`; icon payloads match unchanged `stride.ico` | Static resource comparison, not a new icon design |
| Original assets/version inputs | ICO, window/embedded identity artwork, wallpaper, Cargo manifest/lockfile and resource source hashes preserved | No personal data inspected for this check |

The final CSS/foreground correction changed no Rust logic; the complete Rust log immediately preceding it remains applicable to that logic. Rust coverage includes crypto/authentication rejection, encrypted vault CRUD/tampering/wrong-key/corruption/profile separation, notes preservation, transactional import rollback/cancellation, actual bookmark counts, download states, extension review/runtime separation, exact-origin policy, Lens epochs/geometry, theme contrast, tabs/Spaces and storage migration.

Chromium tests exercise both tab modes, overlay sidebar behavior, shortcuts/command palette, new-tab controls, preview/apply/cancel, upload decoding, favorites, themes/custom-theme actions, Settings routing, metadata-only password/import UI, Lens adapter/crop/cancellation behavior, protected runtime extension controls and existing regressions. Synthetic adapters do not establish third-party provider compatibility. Scale 1.25/1.5/2 coordinate math is tested; physical multi-DPI desktop behavior is not accepted by that math test.

The shell-only benchmark recorded 30 synthetic tabs and five runs of 500 status publications: median baseline about **3,317 ms**, measured updated shell **460 ms**, and 2,500 versus zero tab-strip replacements. See `validation/overhaul-unreleased/shell-benchmark.json`. This is not a browser memory, startup, energy or website-speed benchmark.

## Normal Windows evidence supplied by the user

- **Vault/DPAPI:** all six synthetic CRUD/plaintext-absence/deletion/backup/restore/profile checks passed; DPAPI roundtrip true. Hello availability 0 means available; `authenticationPromptTested=false` remains explicit.
- **Isolated credential form:** all 12 native checks passed on a local mapped HTTPS fixture, including hidden main-world binding/helper, trusted metadata, native isolated fill, no automatic submission, submitted/disappeared events and refusal of an old session after origin change. This test does not combine the vault worker and authentication UI.
- **Cookies/private context:** independent native cookie stores, InPrivate flags, three native clipping views and owned temporary storage cleanup passed. Scope is the native API probe, not every website storage mechanism.
- **WebView2 APIs/extensions:** corrected native probe passed all 11 checks, including CDP capture, DOM/console/performance/live events, actual unpacked MV3 installation/enumeration/disable/removal and cross-profile absence of its synthetic ID. The package only declares storage; execution of storage/content-script/service-worker APIs was not established.

The initial extension probe incorrectly expected zero/one total extensions. Its raw failures are preserved. The corrected ordered, ID-based run revealed two runtime components and passed; the original aggregate JSON has not been rewritten to claim a full-suite pass. Evidence paths are indexed in the current handoff's `native-evidence-index.json`.

Managed native rendering probes failed with navigation status 9 / HRESULT `0x8007139F`; normal-account CDP capture and related APIs subsequently passed. The separate managed DPAPI error is consistent with the token-dependent normal/managed difference. Neither authentication nor encryption was weakened. No current failure is silently reclassified as a pass, and native evidence from an earlier development binary is not final-executable acceptance.

## Native/manual acceptance still required

1. Use a fresh disposable Stride test profile with synthetic credentials; leave personal profiles unchanged. Complete onboarding, cancel/skip import, import later, handle valid/duplicate/malformed/empty CSV, then restart and verify the resulting data and settings.
2. Enable sign-in integration deliberately. Test Save/Update/Not now/Never, account selection, actual Windows Hello/PIN approval and cancellation, changed navigation/origin/form action, private restrictions and a complete vault-to-page fill without Stride submission. Verify notes/folders, encrypted backup and recovery.
3. Test first/repeated Lens capture with results open, changed source/tab/Space, split view, resize and physical DPI changes. Confirm no chrome/sidebar inclusion or duplicate Google tab. Test cancellation, retained-image retry, unsent drafts, actual attachments and useful failures on all six providers. Independently exercise native capture fallback.
4. Test all themes/system changes, custom theme CRUD, wallpaper/recent-image preservation, preview/apply/cancel, keyboard focus, unsaved-editor navigation, horizontal/vertical layouts and small/maximized windows after restart.
5. Test native extension toolbar/options actions and persistence. Use harmless packages to exercise content scripts, storage and service workers; verify profile/private boundaries and unsupported action UI. Direct Chrome Web Store installation, badges and popup action semantics remain unimplemented.
6. Exercise normal navigation, history, bookmarks/folders, permissions, completed-file actions, download pause/cancel/resume and media/download sleep protection. Run startup/idle/five-tab/ten-tab CPU/memory/leak measurements using a repeatable machine/site fixture.
7. Repeat native acceptance on Windows ARM64 hardware. Compilation and PE headers are not execution evidence.

**Release-candidate acceptance remains pending.** The project is not declared ready for a 0.6.1.2 release on the basis of compilation or these component tests. Prior validation history follows unchanged.

---

# Stride 0.6.1 validation

## Automated-tested

- **Rust:** 75 passed, 0 failed, 1 explicitly filtered known managed-token DPAPI round-trip test. New coverage includes discovery across seven browser families with stable distinct source IDs; real synthetic Firefox SQLite snapshots, folders, time conversion, source-byte preservation and snapshot cleanup; password CSV BOM/quoting/multiline/Firefox headers/malformed rejection; manual JSON/CSV history parsing; encrypted bulk-insert deduplication, rollback on a mid-batch failure and refusal to import without a verified backup; provider routes/HTTPS/ports/result URL scoping. Existing synthetic encrypted CRUD/wrong-key/corruption/profile isolation and real native TaskDialog/Windows clipping tests also passed.
- **Shell Chromium DOM:** 202 passed at each of 640x600, 640x850, 900x850 and 1280x850. The real embedded HTML/CSS/JS runs with a recorded Rust bridge and DNS blocked. Added coverage verifies direct region selection, cropped PNG pixels, optional review, automatic dispatch exactly once on release, results-panel presentation/close, all six provider preferences, AI question/attachment/send adapters, preservation of existing drafts, wrong-origin/duplicate/missing-control failures, manual-export choices and native CSV/history request dispatch. It does NOT execute native CDP/file choosers, a real vault worker or live provider websites.
- **Profile chooser Chromium DOM:** 8 passed at both 480x650 and 780x650: cards/search, stable selection ID and checkbox, inline create/avatar/name dispatch, cancellation, inert profile names and viewport bounds. Wide/narrow chooser screenshots were inspected separately from a native Stride window.
- **Script checks:** modified PowerShell test/build scripts parse successfully. Synthetic inputs only; no personal password or source browser database was read for testing.

Evidence is under `validation/0.6.1`. No personal AppData/profile or source browser data was reset, deleted or modified.

## Release and native results

- Both offline Windows release builds completed: **x64 (PE 0x8664)** and **ARM64 (PE 0xAA64)**, product/file version **Stride 0.6.1**. Original ICO frames were verified in both executables. The 72 source/asset hashes are checked against each release manifest; final archive/file checksums are distributed with the packages in `dist/0.6.1`.
- Final packaged x64 migration probe: **23 passed** on owned synthetic roots, including canonical Stride identity, no retired directory creation, unchanged protected-key bytes and conflict-safe source/profile preservation.
- Final packaged x64 native UI/restart probe: **FAILED before shell readiness with WebView2 status 9**. Restart was not run after initial startup failed. This repeats the managed-session runtime blocker; no native browser browsing/capture/upload success is claimed.
- Independent native about:blank CDP/capture/extension probe: **FAILED**, HRESULT **0x8007139F**, group/resource invalid state. Its capture, console, elements and extension checks are false, not passed or mocked. This prevents native acceptance of the new Lens capture path here.
- Final packaged synthetic security readiness: **FAILED at DPAPI vault-key protection**, with no plaintext fallback. Credential import/CRUD/backup/recovery could not proceed under this token. Windows Hello availability was **1 (device not present)**; no authentication prompt was exercised. Synthetic-key encryption/rollback tests passed separately, including an actual deferred-constraint COMMIT failure that verifies rollback and subsequent successful reuse.
- Visual inspection: startup chooser at 480 and 780 pixels and the 900-pixel local Lens selection preview. These are synthetic Chromium renders with a recorded native bridge, not manually verified native website/provider sessions. No authenticated external provider upload or AI response was claimed.
- Physical ARM64 execution remains untested. No new performance/resource-saving comparison is claimed by this focused update.

## Manual acceptance still required

1. On x64 and a physical ARM64 Windows device, open the startup screen with multiple profiles, search, select/create/cancel, toggle its startup preference and verify actual profile data separation. Exercise the normal fallback if WebView2 is unavailable. Check accessibility, DPI and small/tall windows.
2. Import bookmarks/history from real closed source browsers: Chrome, Edge, Brave, Vivaldi, Opera/GX and Firefox. Verify nested folders, duplicate preservation, cancellation/partial failures and unchanged source data. Firefox preference import is unsupported. Unknown browsers require supported export formats.
3. With SYNTHETIC logins first, explicitly export a CSV in Chrome/another browser and import it into each Stride profile. Verify real Windows DPAPI-backed backup, encrypted CRUD/restart, duplicate preservation and restore. Malformed CSV must leave existing records intact. The plaintext source export is intentionally not silently deleted. DPAPI success is not established by the injected-key transaction tests.
4. Open a normal public test page and click Lens, drag/reverse-drag, cancel, review, resize/navigate during capture and save/cancel a PNG. Confirm only the selected pixels reach the selected provider and the original tab remains. Repeat new-tab/private/split/DPI/wide/narrow cases.
5. Test Google Lens/Bing real upload and results, then sign into each AI provider as needed and test image attachment plus the configured question. Test existing drafts, sign-in redirects, upload limits, offline/changed UI and failures. No account authentication is automated or bypassed. AI adapters are interface-dependent and not live-verified; Google controls AI Overview availability.
6. Regression-check website navigation/back/forward/reload, downloads/media/safe sleeping, horizontal/vertical tabs and hover sidebar, setup, new-tab customization/favorites, commands/shortcuts, privacy/site permissions, extensions and existing early developer tools. Full engine/native acceptance remains separate from recorded-bridge DOM tests.

## Not yet implemented

Automatic credential capture/origin-bound autofill; native encrypted browser-password/cookie/extension migration; direct store installation/full extension ecosystem; full docked source debugger/device emulation/profiler; simultaneous same-profile normal windows; per-profile Secure DNS; comparative low-resource/ARM64 benchmarks and leak-soak results. Existing security/native-runtime acceptance gaps remain explicit.

Historical validation below applies to its named release only.
# Stride 0.6.0 validation - first implementation batch

## Automated results

- Rust: 64 passed, 0 failed, one explicitly filtered known managed DPAPI round-trip test. New coverage includes actual native TaskDialog selection/cancellation/checkbox operation, picker launch gating and old-catalog defaults, verification failure before vault access, fixed extension source copies/metadata/options-path restrictions, selected Chrome preference merge, dock geometry, capture size rejection and per-profile external navigation queues.
- Chromium: 174 checks passed at each of 640x600, 640x850, 900x850 and 1280x850. Added tests cover the startup setting, review-before-install tokens and permissions, extension options/private restrictions, docked CDP-result presentation and expression dispatch/input preservation, inert network rows/docking/close, Lens preview/explicit export/provider confirmation/cleanup, opt-in Chrome preferences, F12 and Ctrl+Shift+I. The native bridge is a recorder; these are genuine DOM/CSS tests, not native extension installation, CDP execution, capture or authentication success.
- PowerShell benchmark/build/test script syntax checked.

Final packaged/native results are recorded below. Evidence is in validation/0.6.0. No personal data reset, migration or deletion was performed in this turn.

## Acceptance still required

1. Normal-account Windows Hello/PIN success/cancel/unavailable flows for reveal/copy/restore; DPAPI-backed backup/recovery and relocated personal-profile continuity. Use synthetic credentials first. Capture/autofill remains disabled/unimplemented.
2. Real unpacked extension installation, runtime permissions/enable/disable/remove/options/icons and two-profile separation. Include unsupported APIs and manifest versions; no Chrome Store or popup compatibility claim.
3. Real website DOM/evaluation/console/network/source/metrics in both docks, target changes, closing/reopening, scaling and resizes. Full debugger/emulation/profiler is not implemented.
4. Real website screenshot/crop/PNG save/cancel and manual provider handoff, including private mode and navigation while capture is pending. There is no automatic upload.
5. Native startup picker across actual profile counts/window sizes and persisted settings; repeated launch and external URL handoff to the correct live window. Simultaneous same-profile windows remain unsupported.
6. Controlled x64/physical ARM64 startup, idle/5/10-tab browsing, safe sleeping/media/download behavior and leak-soak benchmarks. Hidden fixture runs do not establish foreground performance or savings.
7. The existing sidebar/tab/session/bookmark/history/download/permissions/setup behavior remains covered by existing automated checks and still needs native desktop regression acceptance for this build.

## Final packaged and native results

- x64 and ARM64 offline release builds completed. Both report Stride 0.6.0; PE architectures are 0x8664 and 0xAA64. Original embedded icon frames match the unchanged ICO. All 64 recorded source/asset hashes match both builds, including the new common-controls manifest.
- Packaged x64 migration acceptance passed 23 assertions on synthetic roots. Existing profiles/sources were preserved and legacy directories were not recreated on fresh/repeated launches.
- Full packaged x64 UI startup failed at WebView2 status 9 before shell readiness. Restart did not run. This repeats the previously recorded managed-session failure; no full native browser UI success is claimed.
- The independent native WebView2 API example waited for synthetic about:blank navigation before exercising production CDP helpers and native extensions. It failed with HRESULT 0x8007139F (invalid state); no native CDP, capture or extension success is claimed. The initial early-exit probe result is retained separately; the expanded probe checked the independent paths.
- Native storage probe created three views, verified their clipping geometry/private-mode configuration and cleaned the owned private directory. Cookie/Profile API access failed with HRESULT 0x8007139F; independent-cookie-store assertions did not pass. Cleanup success does not establish cookie or website-storage isolation.
- Synthetic security readiness failed at Windows DPAPI protected-key creation, with no plaintext fallback. Subsequent credential CRUD/backup/recovery stages therefore did not run. Noninteractive Hello availability returned 1 (device not present); no actual authentication prompt was exercised. The real native picker test is separate from these unavailable verification/engine APIs.
- The corrected benchmark runner's zero-website-tab baseline reached the same WebView2 status 9 failure and recorded Measured=false. Five/ten-tab workloads were not run after that blocker. No CPU/memory/startup comparison or savings is claimed. The initial one-item JSON fixture serialization error was fixed; its earlier failed fixture report is retained separately for traceability.
- Visual inspection covered extension-review padding/permission explanations, narrow right docking with internal content reserved correctly, and local Lens preview/export controls. These are synthetic shell previews with a recorded native bridge, not native website screenshots or successful extension installs.

The exact result JSONs/logs, fixture preview images, 64-test Rust output, 174-check per-size DOM results, architecture/icon manifests and ZIP verification are under validation/0.6.0. No personal AppData directory/profile or existing release was reset/deleted. Desktop x64 and physical ARM64 acceptance remains outstanding.
Historical validation follows.
# Stride 0.5.2 - identity and layout validation

- **Rust automated:** 53 passed, 0 failed, 1 explicitly filtered out (the known
  managed-session DPAPI round-trip failure). Nine identity cases exercise fresh
  roots/repeated launches, verified adoption with preserved key bytes, conflicting
  default and additional profiles, a real Windows file-sharing lock and retry,
  separate CEF/cache-only recovery, invalid catalog/active-host refusal, retired
  overrides, interrupted catalog publication, and actual Windows AppUserModelID
  set/get. Synthetic data only; no real passwords were read or logged.
- **Chromium automated:** 148 passed at each of 640x600, 640x850, 900x850 and
  1280x850. The entire composition is centered 26px above the content midpoint;
  search/customization/favorites/sidebar/keyboard checks remain covered. These
  execute the real shell with a recorded native bridge, not a full WebView2 app.
- **Visual inspection:** wide and short-window shell screenshots inspected. Large
  wordmark, tighter search/shortcut grouping and full wallpaper are retained.
- **Personal data:** AppData inspection was read-only. No personal root was
  migrated, reset, erased or overwritten by this session. Production migration
  runs from the new executable during its next normal Windows launch.

**Release results:** x64 and ARM64 offline release builds completed. Product and
file version are Stride 0.5.2, PE architectures 0x8664/0xAA64, and each embedded
icon matches the unchanged source ICO. Packages are in `dist/0.5.2`.

**Packaged x64 migration:** 23 assertions passed against isolated synthetic
LocalAppData roots: fresh/repeated root selection, no legacy directory creation,
ignored retired environment variable, explicit old-path rejection, legacy data
adoption/source retention/key-byte equality, conflict-safe profile recovery and
separate CEF preservation. An initial concurrent probe correctly refused migration
while the native smoke process was active; rerunning after that process exited
passed. This was test-process overlap, not a personal-profile migration failure.

**Packaged native browser:** startup failed with WebView2 status 9 before shell
readiness. Restart did not run. The failure repeats the managed-session limitation
seen in earlier releases. Passing DOM checks and migration probes do not establish
desktop browsing success. Physical ARM64 navigation, live legacy-profile cookie
continuity and same-account DPAPI unlock after relocation require desktop
acceptance. Old CEF executables retain their old paths; only CEF source was updated.

Evidence is in `validation/0.5.2`: Rust output, four DOM result/screenshot pairs,
packaged migration results, concurrent-refusal result, native startup report/log,
source identity audit and both architecture/icon manifests. No user data was reset.

Historical results below refer to prior releases.

# Stride 0.5.1 - new-tab layout validation

- Automated Chromium UI: 148 checks passed at each of 640x600, 640x850, 900x850 and 1280x850. The wordmark's bounding-box center matches the available content center within 2px. Existing search/customization/favorites/keyboard/sidebar checks continue to pass.
- Visual inspection: inspected wide and short-window screenshots of the actual shell with the bundled wallpaper. The larger wordmark/search arrangement is visible, and the narrow/short customization entry uses a gear to avoid overlapping the Add Shortcut control.
- x64 offline Cargo check passed. The product change is CSS and the customization button markup; no new Rust unit tests were added or claimed as run for this layout-only change.
- Current evidence is under validation/0.5.1. Release build and packaged native smoke results are recorded after packaging below. Native startup previously failed WebView2 status 9 in this managed session; DOM previews are separate from desktop acceptance.

## Final release results

x64 and ARM64 release builds completed offline. Both executables report 0.5.1, their PE architectures are x64/0x8664 and ARM64/0xAA64, and their embedded icon frames match the unchanged source ICO. Packages are under dist/0.5.1.

The exact packaged x64 executable was launched using an isolated development profile. Native startup failed with WebView2 status 9 before shell readiness; restart did not run. This matches the previous managed-session limitation. The four passing shell UI runs and inspected screenshots do not establish native desktop acceptance. Physical ARM64 runtime testing remains outstanding.

Evidence: validation/0.5.1 contains the four Chromium result JSONs/screenshots, native startup report/log and build/icon manifests. No personal profile was reset.
Historical results below refer to prior releases.
# Stride 0.5.0 - validation

## Implemented versus tested

- **Rust automated:** 44 tests passed. The known failing DPAPI round-trip was explicitly skipped and is not counted as successful. New coverage verifies bundled PNG/default preferences and round-trip, exact old-template migration while preserving customization, nested-folder merge/idempotency, partial import failure, early cancellation, a real consistent SQLite snapshot with unchanged synthetic source database, snapshot cleanup, preservation at history limits, Space removal with live/closed/pinned/group metadata, and native menu command/provider filtering. Existing encrypted vault, profiles, private cleanup, sidebar clipping and shortcut tests continue to pass.
- **Chromium automated:** 148 checks passed at each of 640, 900 and 1280 pixels using the real shell HTML/CSS/JS with a recorded native bridge. New cases cover profile/type selection, unavailable type disabling, worker progress, partial-error reports/cancellation, nested-folder ancestor filtering, eight-step setup and identity/privacy/performance actions, native-menu descriptors/command identity/keyboard dispatch, inert source text, ranked address completion/Arrow keys/Enter/Tab/Escape/empty input, no provider requests when disabled/private/cancelled, and offline decoding of the original wallpaper. Existing sidebar, tabs, favorites, customization, vault UI and command shortcuts remain covered. A test fixture provides engine command descriptors; these tests do not establish native save/copy/inspect success.
- **Visual inspection:** Inspected the supplied root wallpaper and Chromium screenshots at small and wide sizes. The new-tab page shows the original wallpaper, stride. wordmark and compact rounded search without a global dim overlay. This is a shell preview, not a manually verified Stride window.
- **User-reported acceptance of previous build:** The user confirmed that the 0.4.2 sidebar works and favicons load. This is limited to the reported features, not a blanket verification of the roadmap.

## Manual/native acceptance still required

1. Run the matching complete package on normal x64 and physical ARM64 Windows. Check ordinary navigation, downloads, tab/layout/session restoration and the existing shortcuts.
2. On an isolated fresh profile, finish all eight setup steps with a name/avatar and privacy/performance choices. Restart and verify identity/preferences/onboarding. No personal profile should be reset again.
3. Import selected categories from a disposable real Chrome profile. Verify nested folders, duplicates, history, locked-file partial failures, cancellation and another Stride profile's independent data. Chrome fixture tests do not establish every installed Chrome schema/lock case.
4. Right-click real pages, selected text, editable/password fields, images/links, and cross-origin frames. Check available native save/copy/paste/print/inspect commands, submenus, keyboard navigation, dismissals, split panes and 100/150/200% scaling. Multiple normal windows for the same profile remain disabled; inspect is detached. The new source viewer needs native CDP response testing.
5. Test wallpaper/default reset and customized backgrounds in two profiles and across restart. Test Space edits/removal/reopen/restart without losing groups or tabs.
6. Existing security acceptance remains outstanding: cookie/storage isolation and successful DPAPI key unlock plus encrypted backup/restore under the normal Windows account. No new password capture/autofill or Windows reauthentication is claimed.

## Release results

Both Windows release builds completed offline with no compiler warnings. x64 is `dist/0.5.0/x64/Stride.exe` (PE 0x8664); ARM64 is `dist/0.5.0/arm64/Stride.exe` (PE 0xAA64). Both report version 0.5.0, preserve the original ICO frame and include matching CRT DLLs. Full archives are `Stride-0.5.0-windows-x64.zip` and `Stride-0.5.0-windows-arm64.zip` in `dist/0.5.0/`. Build manifests record source, executable and original asset hashes. All 50 recorded source files match both packages, and the complete original PNG byte sequence was found inside each executable.

The exact packaged x64 executable was launched against a new isolated development profile. Native smoke FAILED before shell readiness with WebView2 status 9; restart was not run. Its generated profile is still in first-run state. This repeats the managed-session startup limitation of earlier builds. No native menu execution, CDP source retrieval, complete setup walkthrough, normal browsing, or ARM64-device success is inferred from it. No personal application-data directory or profile was reset.

Evidence is under `validation/0.5.0/`: 44-test Rust output, per-width 148-check Chromium results/screenshots, native startup report/log, build/icon manifests and final ZIP hashes. DOM native-bridge recording, source validation, actual native startup failure and user-reported earlier acceptance are distinct results.

The historical sections below retain prior validation evidence; the current section supersedes older counts and pending-work descriptions.
# Stride 0.4.2 — validation status

## Automated

- Rust unit suite: 36 passed; the known Windows DPAPI round-trip test was explicitly skipped because this managed account fails DPAPI with system error 2. No DPAPI success is claimed.
- Chrome import fixtures: nested/deduplicated bookmark JSON, unsafe/credential-bearing URL rejection, read-only SQLite history query, and Chrome-to-Unix visit timestamp conversion passed using synthetic data.
- Vault restore: synthetic file-pair staging/replacement and preservation of an unrelated file passed. Existing encrypted vault tests cover authenticated record CRUD, wrong key/tampering/corruption, backup database snapshots and recovery with synthetic keys. The actual DPAPI-backed restore path still needs a normal Windows user-account test.
- Chromium shell UI passed at 640, 900 and 1280 pixel widths, 123 checks each. Added checks cover context-menu rendering/action dispatch, favicon URI rendering/fallback, and confirmed selection of a profile-owned vault backup. These are DOM/action-recorder checks, not native WebView2 integration.
- Both release builds completed offline. x64 PE machine `0x8664`, ARM64 PE machine `0xAA64`; both file versions are 0.4.2 and both embedded ICO frames match the source `stride.ico`. Matching CRT DLL architecture and package hashes are recorded in build manifests.

## Release and native result

The complete archives are `dist/0.4.2/Stride-0.4.2-windows-x64.zip` and `dist/0.4.2/Stride-0.4.2-windows-arm64.zip`. The fresh x64 unpacked build is `dist/0.4.2/x64/Stride.exe`. ARM64 is at `dist/0.4.2/arm64/Stride.exe`.

The packaged x64 smoke test failed before shell readiness with WebView2 status 9. The restart phase did not run. This confirms the native browser interactions (favicon retrieval, Chrome file import, context-menu cutout display, and DPAPI backup restoration) remain unverified in this managed session; it does not negate the passing synthetic/DOM checks. No personal browser data or profiles were reset for 0.4.2.

Evidence is under `validation/0.4.2/`: build manifests, icon checks, ZIP hashes, Rust test output, per-width Chromium results, and the native startup error.

## Not manually verified

- FaviconChanged/API behavior against live sites, including in-page-declared icons, redirects, broken icons, and profile restart.
- Chrome import against a real Chrome installation, open/locked databases, very large histories and multiple real Chrome profiles.
- Painted and keyboard-operable context menus over live pages.
- Creating a real DPAPI-backed backup and restoring it under the user's normal Windows account. The current managed DPAPI test fails with system error 2.
- Complete normal browsing and private/profile/storage acceptance under the packaged app, or runtime behavior on physical ARM64 Windows. The previous managed WebView2 startup probe failed at status 9.

Do not treat a successful build, synthetic UI, SQLite fixture or file-staging test as native app acceptance. Password import, cookies, external Chrome settings, page save/print/source/inspect, and Windows user-presence reauthentication remain unimplemented.
# Stride 0.4.1 — sidebar validation

Implemented: delayed hover expansion/collapse, cancellation on re-entry, animated width synchronized to native clipping, persistent expansion setting, stable48px content inset, horizontal sidebar without tabs, and stride./search visibility NTP update.

Automated-tested: 32 Rust tests passed; the existing failing DPAPI roundtrip was explicitly excluded. Real hidden Win32 windows test clipping boundaries and unchanged window rectangles at640x420,1280x850, and2x scaling. The native isolation probe additionally reports native_sidebar_views_verified=3 for three actual WebView2 child windows, checking excluded/visible region points and exact before/after window rectangles. The overall isolation probe still fails its unrelated cookie-read phase (HRESULT0x8007139F), not the sidebar region checks.

Chromium DOM tests cover160ms activation delay, expansion without clicks, content/address geometry invariance, native-width action payloads, selection, brief exit/re-entry, automatic collapse, persistent expansion after leaving, layout independence, horizontal label visibility, no duplicate tabs and search visibility preview. The native bridge is a recorder in those DOM tests; native region coverage comes from separate real Win32/WebView2 probes, not that recorder.

Manually verified: none of the new painted website hover flow. Packaged full WebView2 navigation must still be tested on the normal desktop; managed startup status9 is an existing environmental failure. Do not count compilation, synthetic pointer dispatch or region geometry alone as proof that arbitrary websites paint/interact correctly beneath the sidebar. Test live websites and split view at100/150/200% scaling on x64 and ARM64 devices before final acceptance.

Per-profile persistence of Keep sidebar expanded is covered by serializing/reloading the real profile preferences. Hover itself never writes the profile. Existing personal profile/reset backups remain untouched.
640: 116 passed
900: 116 passed
1280: 116 passed

# Stride 0.4.0 validation

Implementation is not the same as a successful native acceptance test. No manual browser verification is claimed for this update.

## Automated results

| Check | Observed result |
| --- | --- |
| x64 / ARM64 release, PE, runtime DLLs and icon | Built both releases offline/locked; PE x64 0x8664 and ARM64 0xAA64, matching runtime DLLs; unchanged ICO frame verified in both |
| Rust behavioral suite | 30 passed; 1 separate DPAPI test fails (not hidden or counted as passed) |
| DPAPI roundtrip | FAILED in managed Windows session: error 2, system cannot find the file specified; no plaintext fallback |
| Chromium shell UI at 1280 and 640 pixels | 98 checks passed at each width |
| Local strength checker | 14 checks passed: bundled zxcvbn, common/weak detection, length, estimates/limitations, generator, mask/reveal/clear/departure, zero normal network calls, deliberate CSP outbound probe blocked, no successful HTTP resources |
| Actual host resource measurement | Rust test obtains nonzero process memory using Win32 |
| Native isolation probe | Cookie-read phase FAILED: Profile API HRESULT 0x8007139F. Native InPrivate flags passed on all three constructed views and owned private storage cleanup passed; cookie isolation not proven |
| Full packaged WebView2 UI / restart / private | Current packaged x64 normal and private runs FAILED startup status 9; restart phase did not run |
| Installed default-profile backup/reset | Closed by user, closed-profile backup created and every file hash verified. AppData reset still pending normal desktop launch; managed writes denied |

Rust coverage uses synthetic data only: native CNG AES-256-GCM known answer, wrong key/AAD/tag/ciphertext rejection, generator/wiping, encrypted SQLite CRUD/delete, empty-vault key authentication, damaged/missing protected key and corrupt database handling, independent vault identity/keys, transactional migration failure/rollback/retry, encrypted snapshot recovery with matching/wrong keys, profile metadata/history/preferences/NTP separation, safe recoverable profile deletion, reset with exact original backup and preservation of other profiles/private sessions, profile-owned image persistence/private read path, coalesced persistence, conservative sleep exclusions, existing tab/session/navigation behavior and a real hidden Win32 frame test. A real locked-file cleanup test verifies that the external ownership sidecar survives partial deletion and a subsequent retry removes the session. Synthetic-key tests do not establish DPAPI success.

Chromium shell acceptance uses the actual HTML/CSS/JavaScript and a recorded native bridge. It verifies horizontal/vertical exclusivity, caption placement/actions, sidebar rail, adaptive themes, multiple new tabs, engine preference, favorites add/edit/delete/reorder, image/color/preset/custom gradient preview/payloads, left drawer/controls, search/favorite appearance, confirmed reset, existing download/permission/command/keyboard behavior, new settings categories and controls, resource values/partial labels, profile name/icon/create/open/edit/delete confirmations, masked password editor/reveal confirmation/clear, sandbox attributes, private indicator and every setup step. This verifies DOM behavior and action payloads, not native profile storage/cookies, actual privacy enforcement, clipboard behavior or website rendering. The harness's --no-sandbox is only for the local synthetic Chrome process and is never passed to Stride/WebView2.


The original private-startup cleanup attempt exposed a partial-deletion bug: a locked file outlived the marker stored inside the deleted tree. The fix keeps the marker beside the session directory. The rebuilt packaged private run still failed rendering, but its session directories and ownership markers both returned to zero, and no normal profile.json was written. The native synthetic probe also verified native InPrivate flags and directory cleanup before failing its later cookie-read phase. These are narrower successes than full private website-storage isolation.

Final evidence files are under validation/0.4.0: chromium-ui-640.json, chromium-ui-1280.json, result.json (checker), dpapi-roundtrip.txt, storage-audit.json, native-ui-normal-final.txt, native-ui-private-final.txt, native-isolation-final.json and installed-profile-backup.json. Build-specific PE/icon/source checks and hashes accompany each package.
## Installed profile and reset status

Exact audited application/default profile root: C:\Users\Newsy\AppData\Local\AirFlight. Normal content storage: WebView2; trusted shell storage: UIWebView2; old private leftovers: Private; NTP images: NewTabAssets. No separate LocalAppData/Stride or Roaming/Stride installation was found. The original profile lacked onboarding state and contained no manual or readable native saved-password records. Engine history/cookies are included in reset scope even though Rust history is empty.

The managed filesystem allows writes in Documents/temp, not AppData. A no-write ReadWrite handle to the installed profile returned UnauthorizedAccessException. Closing/stopping the old verified dist/0.3.1/x64/Stride.exe process was also denied; it remained running when checked. The user then closed Stride and the process list was verified empty. A closed-profile copy was created at C:\Users\Newsy\Documents\Stride-profile-backups\default-20261115-223741-46a0a71f: 2,839 files / 597,125,843 bytes, every source/copy SHA-256 matched. BACKUP-MANIFEST.json records the exact paths/hashes; other profiles were not copied. No AppData deletion/reset has occurred yet. Source/project/build/executable files and other profiles were not deleted.

The prepared one-shot reset request is intended only for this user's unpacked x64 release, excluded from ZIPs. Close every old Stride process, then launch that Stride.exe normally on the desktop. Before rendering, it verifies the exact LocalAppData root and no other Stride process, moves default-owned data into AirFlight/Backups/default-<random ID>, writes a fresh profile with onboarding_complete=false, selects default, records last-default-reset.json and DEFAULT-PROFILE-RESET-RECEIPT.json, and consumes the request. Failed authorization/process checks preserve the request and report the error. The receipt records the actual backup location and exact moved paths. This deferred operation has NOT run yet and must not be described as a completed reset.

Reset scope: default profile.json and known temp; default WebView2/UIWebView2 cookie/history/cache/storage directories; NTP assets; vault DB/key/journal files; vault backup directories; startup log; default-owned marked private sessions and legacy default private folders. Profiles/, other profile data/private sessions, catalog identities, DeletedProfiles/, previous Backups/ and unrelated Windows/source/build files stay. Restoring requires closing Stride, preserving the fresh profile, then moving the selected backup's contents back to the same root (keep catalog/other profiles).

## Manual acceptance still required

1. Run the new x64 release from a normal Windows session after closing older Stride processes; verify the reset receipt and recoverable backup, then all six setup steps and ordinary browsing.
2. Open multiple new tabs, switch engines/layouts, customize image/solid/preset/custom gradient/search/favorites, restart and verify the same profile restores settings/assets. Repeat in another profile and verify independent bookmarks/history/sessions/settings/vaults.
3. Create/name/icon profiles, switch/focus open profiles and close/delete a disposable profile; confirm its recoverable storage and other profiles remain intact.
4. Use synthetic cookie/localStorage/IndexedDB/service-worker test data across two profiles and private windows. Verify native InPrivate flags, no normal/private sharing, no private Rust history, cleanup after all private windows close and unchanged normal cookies/history. Downloads must still visibly remain on disk.
5. Check third-party cookie blocking, tracking modes and DNT on controlled sites; test per-site permissions, selected clear-data categories and automatic exit clearing, including failure reporting.
6. Measure actual loaded/sleeping/runtime processes and memory before/after timeout. Active/split, downloads, live media, sockets, workers, Web Locks, edited forms, allowed background permissions, pinned and Keep awake tabs must stay protected. Verify wake, setting persistence, restart GPU behavior and startup unloading. No numeric efficiency improvement is claimed yet.
7. Under the real Windows account, verify DPAPI protects/unlocks a newly created synthetic vault, all CRUD/reveal/copy/expiry behavior, encrypted backup plus recovery, missing/wrong key/corruption failure and migration with disposable legacy records. Do not use real passwords for acceptance.
8. Run native checker/frame network isolation and keyboard checks inside WebView2. Confirm leaving clears input. Chromium evidence does not substitute for that host test.
9. Run the ARM64 release on an ARM64 Windows device. Cross-compilation, PE/icon verification and x64 UI tests do not establish ARM64 runtime correctness.

Unsupported/not implemented features are listed explicitly in IMPLEMENTATION.md. No normal website compatibility, privacy enforcement, private cleanup or DPAPI property is labelled manually verified just because it compiled.
## Major update first batch — current evidence

31 Rust tests passed after forcing a fresh package compilation; the new numbered-tab test checks pinned order, current Space isolation, last selection and out-of-range behavior. The known DPAPI test was explicitly excluded and is not counted as passed. Chromium at640 and1280 passed102 checks each, including numbered and reverse-tab shortcut dispatch. Native shortcut delivery during real website use remains unverified. No claim is made that the complete major update is finished.

The old pending personal reset did execute outside the managed session. Its receipt reports a backup at LocalAppData/AirFlight/Backups/default-c1f6e2de001373932fa31f49fdf193b5 and moves profile.json, WebView2, UIWebView2, NewTabAssets, startup.log and Private/4400-1794713622195. That receipt verifies the reset operation, not a complete setup/browsing walkthrough. Historical pending-reset statements above describe the earlier validation point.
Final packaged 0.4.1 x64 attempt: full UI still failed before ready with WebView2 status9; restart did not run. The final packaged native probe again verified native_sidebar_views_verified=3, then failed its separate profile-cookie read with0x8007139F. Both final release PE/DLL architectures, original icon and exact source hashes were verified. Evidence: validation/0.4.1/native-ui.txt and native-sidebar-final.json. No personal profile was reset during these tests.


## Acceptance continuation - 2026-11-18

Recovery: build-tools/acceptance-recovery-20261118-110332-75315e (135 original files hash-verified). Evidence: validation/overhaul-unreleased/acceptance-20261118-110332-75315e.

Verified: original supplied dark/light Lens PNG bytes match their embedded data URIs and the recovery copy; original artwork files are unchanged. Chromium DOM passes 291 checks at requested 1280x850 and 640x450; a 1920x1080 run initially emitted no completed report, then passed 291 with the harness virtual-time budget increased to 20 seconds. All failed/incomplete logs are preserved. Final runs after the icon display-size adjustment are recorded separately.

Rust: 91 run, 90 passed, one failed, zero filtered. The failure remains profile::tests::encrypted_credential_roundtrip, Windows error 2 under the managed token. New admission test confirms acceptance modes refuse existing/unrelated directories without altering data. Managed production import probe completed metadata-only preview and cancellation without creating storage, then failed at encrypted commit. This is not a successful native import acceptance run. The previously supplied normal-account DPAPI evidence remains valid at its prior documented component scope.

Packaging preflight was tested against a synthetic previous package: refusal passed and previous bytes remained unchanged. PowerShell scripts parse without errors. Native import/verification/extension/restart probes require normal desktop execution; the new probes are not reported as passed merely because they compiled. Use scripts/test-release-acceptance.ps1 -VerifyWindowsConsent; cancel the first Windows prompt and approve the second. This never opens personal profiles. Full browser password UI, picker/onboarding import, live Lens providers, physical scaling and ARM64 execution remain unverified. Version stays 0.6.1 and release acceptance is pending.


### Lens capture ordering and fixture safety - 2026-11-18
A source-confirmed ordering risk was corrected: after clearing a selection and activating its source tab, Stride now applies native visibility and viewport bounds before freezing Lens geometry and requesting the screenshot. Previously synchronization occurred later in publish(). Live acceptance is still pending; this is not a claim that all provider or DPI bugs are fixed.

The native UI acceptance now uses an actual separate website WebView serving a mapped local HTTPS color-quadrant fixture. It checks repeated captures while selection remains open, both tab layouts, fresh source tokens, crop aspect ratio and known website pixels, without external uploads. Synthetic UI mode suppresses discovery of the interactive account's real browser profiles. The interactive credential probe explicitly uses the existing production function to disable WebView2's parallel password/autofill store. These test additions are implemented, not yet accepted on the normal desktop.

The extension restart test was strengthened to compare a persisted random storage marker rather than a counter that could be incremented by test reloads. Negative disable/remove checks wait before asserting no content script. The extension example compiles for x64 and ARM64; runtime results remain pending. Prior package snapshots are preserved; final packages will use a new output directory for the capture-ordering fix. Version stays 0.6.1.


### Normal-account results and Lens route boundary - 2026-11-18
Read the user's root console report and the original generated summary from build-tools/release-acceptance-3e8917e371db4cd5bbe9eb5f7d08e675; the original report is preserved in the acceptance evidence directory. Password CSV/vault integration passed all 11 checks. Native browser UI passed 93 initial and 9 restart checks, including all five themes, uploaded wallpaper/favorites/search/custom-theme persistence, three new-tab captures and repeated actual website captures with correct pixels in horizontal and vertical layouts. These are user-run native automated results, not a claim of manual live-provider acceptance. Tested x64 executable SHA256: 92891ad86ad67dac6864804f05b2ed00a9aa3e3df4b07c6a6d1073ead67de007.

MV3 native installation passed 8 checks; restart passed the 9 installation/storage/worker/options/isolation checks, then failed with navigation status 9 when disabling while the extension's options document was active. The probe now returns to its local HTTPS fixture before disabling. Retest required. Verification stopped because the user approved the first prompt that the test expected cancelled; this is not an authentication bypass or a proven denial-path pass. The user confirmed the first approval. Retest requires cancelling the first prompt and approving the second. scripts/retest-acceptance.cmd reruns only these affected components and saves a unique JSON in the project root.

A separate regression exposed a Lens upload boundary mismatch: Rust restricted provider paths, while the async JS helper excluded only sign-in paths. Added route checks to match Rust on every async iteration, including a provider switching to settings during attachment handling. The pre-fix DOM harness failed after 291 existing checks at the new route assertion. With the fix and fixtures using the actual Claude /new and Gemini /app startup paths, all 298 checks pass at 1280. This verifies the local route/cancellation guard, not live provider attachment delivery. Final builds will use another unique package directory; all earlier packages remain preserved. Version remains 0.6.1.


### Live website feedback and automatic capture - 2026-11-18
User-observed Google Lens report: first new-tab image search succeeded; website capture/upload and repeat remained unsuccessful/unverified, and the user saw the provider tab. Original report is preserved in google-manual-first/report.json. Do not treat this as a full live-provider pass. The same report requested automatic screenshot capture in Settings.

Created a 139-file verified checkpoint at build-tools/lens-followup-recovery-20261118-124503-4b3dd1 before follow-up changes. Implemented transient owned sidecar pages in the existing Browser model: desktop Lens results are excluded from both user tab layouts, numbered/next-tab navigation, session restoration and recently closed entries, and close with their owner. Normal/narrow provider tabs remain available. Existing saved user tabs are preserved. Added stale native-page cleanup to release closed sidecars.

Added an opt-in visible-page automatic capture mode to existing Lens settings. Region selection remains the default, and Review before sending still requires explicit Search. With automatic capture and review off, the user's Lens click sends only the visible browser page to the configured provider. No desktop or background capture. Updated review guidance and toolbar labels. Main-document DOMContentLoaded now allows capture without waiting for slow page resources; navigation IDs continue to reject stale documents. Opt-in local Lens diagnostics record stage/IDs/geometry only, never images, credentials, cookies or request tokens. Improved provider failure messages.

Rust after these additions: 95 tests, 94 passed, one known managed DPAPI failure, zero filtered. New sidecar lifecycle/session and capture-preference/document-readiness tests passed. Chromium DOM: 304 passed at 1280 including explicit automatic-capture settings and preservation of review. Native tests and live website/repeat validation for this follow-up remain pending. test-lens.cmd now runs the native UI/restart tests plus a signed-out manual Google Lens test on a fresh profile configured for automatic capture; reports go to the project root. Version remains 0.6.1; prior packages are preserved.


### Automatic/sidecar build checkpoint - 2026-11-18
Both Windows x64 and ARM64 release-mode builds completed for the automatic-capture/sidecar follow-up. Snapshot directory: validation/overhaul-unreleased/acceptance-20261118-110332-75315e/unreleased-packages-automatic-sidecar. x64 SHA256 3f6be48e22762124789c41aab9afa1fa6e2a6f5f76fa38b62ebb06e172018d91; ARM64 SHA256 09228cabc69f75c0f92933bd6573d89a994bc9192a27d0342b1941f575515006. Architecture, original application ICO, ZIP contents and compiled-input hashes verified, with identical inputs across architectures. No previous packages were replaced.

Current automated verification: Rust 95 run / 94 passed / one managed DPAPI error 2 / zero filtered (rust-tests-auto-final.txt). Chromium DOM 304 passed at requested 640x450, 1280x850 and 1920x1080. PowerShell scripts parse without errors. Native password/import and extension proofs remain accepted at their documented component scope; current model/automatic-capture UI and live website/repeat retest is requested via test-lens.cmd and remains pending. All test data is synthetic or a deliberately selected signed-out public page. No personal profile was reset, no version advanced, and no publication occurred. Latest detailed scope is ACCEPTANCE-REPORT.md and acceptance-matrix.json.
