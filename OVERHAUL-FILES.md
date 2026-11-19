# Overhaul file inventory

63 modified/new application, script, example and documentation files relative to the preserved implementation baseline. `examples/feature_probe.rs` existed before the baseline copy and is correctly marked modified. User-supplied `AGENTS.md` is policy input, not an attributed code change. Pre-existing older documents omitted from that baseline are excluded from change attribution and remain untouched.

## Modified existing files

- [examples/feature_probe.rs](examples/feature_probe.rs)
- [IMPLEMENTATION.md](IMPLEMENTATION.md)
- [scripts/chromium-ui-test.js](scripts/chromium-ui-test.js)
- [scripts/test-chromium-ui.ps1](scripts/test-chromium-ui.ps1)
- [scripts/test-profile-chooser.ps1](scripts/test-profile-chooser.ps1)
- [src/bridge.rs](src/bridge.rs)
- [src/chrome.css](src/chrome.css)
- [src/developer_tools.rs](src/developer_tools.rs)
- [src/extensions-ui.js](src/extensions-ui.js)
- [src/extensions.rs](src/extensions.rs)
- [src/lens-ui.js](src/lens-ui.js)
- [src/lens-upload.js](src/lens-upload.js)
- [src/lens.css](src/lens.css)
- [src/lens.rs](src/lens.rs)
- [src/main.rs](src/main.rs)
- [src/native.rs](src/native.rs)
- [src/new_tab.rs](src/new_tab.rs)
- [src/newtab.css](src/newtab.css)
- [src/newtab.js](src/newtab.js)
- [src/password-check.html](src/password-check.html)
- [src/password_csv.rs](src/password_csv.rs)
- [src/product-ui.js](src/product-ui.js)
- [src/product.css](src/product.css)
- [src/profile-chooser.js](src/profile-chooser.js)
- [src/profile.rs](src/profile.rs)
- [src/profile_chooser.rs](src/profile_chooser.rs)
- [src/security_readiness.rs](src/security_readiness.rs)
- [src/shell.html](src/shell.html)
- [src/shell.js](src/shell.js)
- [src/vault-ui.js](src/vault-ui.js)
- [src/vault.rs](src/vault.rs)
- [src/vault_worker.rs](src/vault_worker.rs)
- [VALIDATION.md](VALIDATION.md)
- [WORK_IN_PROGRESS.md](WORK_IN_PROGRESS.md)

## Added files

- [examples/credential_probe.rs](examples/credential_probe.rs)
- [EXTENSIONS-COMPATIBILITY.md](EXTENSIONS-COMPATIBILITY.md)
- [ICONS-0.7.0.md](ICONS-0.7.0.md)
- [OVERHAUL-FILES.md](OVERHAUL-FILES.md)
- [OVERHAUL-REPORT.md](OVERHAUL-REPORT.md)
- [OVERHAUL-STATUS.md](OVERHAUL-STATUS.md)
- [scripts/benchmark-shell.py](scripts/benchmark-shell.py)
- [scripts/test-interactive-acceptance.ps1](scripts/test-interactive-acceptance.ps1)
- [scripts/test-native-overhaul.ps1](scripts/test-native-overhaul.ps1)
- [scripts/verify-build-icons.py](scripts/verify-build-icons.py)
- [SECURITY-INTEGRATION.md](SECURITY-INTEGRATION.md)
- [src/capture.rs](src/capture.rs)
- [src/credential-agent.js](src/credential-agent.js)
- [src/credential_session.rs](src/credential_session.rs)
- [src/credentials-ui.js](src/credentials-ui.js)
- [src/credentials.rs](src/credentials.rs)
- [src/customization.css](src/customization.css)
- [src/download_state.rs](src/download_state.rs)
- [src/downloads-ui.js](src/downloads-ui.js)
- [src/downloads.rs](src/downloads.rs)
- [src/icons.js](src/icons.js)
- [src/navigation_epoch.rs](src/navigation_epoch.rs)
- [src/password-import-ui.js](src/password-import-ui.js)
- [src/settings-ui.js](src/settings-ui.js)
- [src/settings.css](src/settings.css)
- [src/themes-ui.js](src/themes-ui.js)
- [src/themes.css](src/themes.css)
- [src/themes.json](src/themes.json)
- [src/themes.rs](src/themes.rs)

## Generated tooling and artifacts

The implementation also produced disposable synthetic stores, screenshots, logs and helper scripts. These are not personal browser profiles or release packages:

- `target/x86_64-pc-windows-msvc` and `target/aarch64-pc-windows-msvc`: compiler outputs.
- `validation/overhaul-unreleased`: preserved batch results and development binary snapshots. `LATEST-HANDOFF.txt` points to the current one.
- `build-tools/overhaul-baseline-20261117-174234`: original source/assets/scripts/documentation recovery copy.
- `build-tools/overhaul-recovery-20261118-102025-a9028a9c`: verified resume checkpoint.
- `build-tools/handoff-20261118-103653-4ef442-preview-recovery`: verified pre-fix preview/test files.
- `build-tools/stride-ui-preview-*`, `native-*`, `security-test-*`, `isolation-*`, `extension-*`, `csv-review-*`, `vault-*`, `profiles-test-*`, `shell-benchmark-*` and related synthetic test fixtures.

Generated flat helper scripts created/updated during the task:

- `build-tools/add-overhaul-tests-a.py`
- `build-tools/add-overhaul-tests-b.py`
- `build-tools/add-overhaul-tests-d.py`
- `build-tools/add-overhaul-tests-e.py`
- `build-tools/credential-form-hardening.py`
- `build-tools/edit-credential-integration.py`
- `build-tools/edit-overhaul-a.py`
- `build-tools/edit-overhaul-b.py`
- `build-tools/edit-overhaul-b2.py`
- `build-tools/extensions-metadata.py`
- `build-tools/final-polish.py`
- `build-tools/finish-credentials.py`
- `build-tools/fix-extension-probe-order.py`
- `build-tools/fix-lens-lifecycle.py`
- `build-tools/harden-credential-integration.py`
- `build-tools/icons-and-tabs.py`
- `build-tools/integrate-themes.py`
- `build-tools/inventory-overhaul-files.py`
- `build-tools/lens-document-epochs.py`
- `build-tools/lens-epoch-regressions.py`
- `build-tools/lens-ui-reliability.py`
- `build-tools/native-probe-improvements.py`
- `build-tools/newtab-editor-overhaul.py`
- `build-tools/newtab-final-edges.py`
- `build-tools/protect-runtime-extensions.py`
- `build-tools/settings-integration.py`
- `build-tools/tabs-cache.py`
- `build-tools/ui-polish-e.py`
- `build-tools/update-customizer-tests.py`
- `build-tools/write-overhaul-docs.py`

The original Cargo version, lockfile, Windows resource source, custom icon assets and default wallpaper were hash checked unchanged. Existing `dist` packages and personal application-data directories were not overwritten or reset. The machine-readable source-change inventory in the handoff directory includes final file hashes.


## Selected acceptance continuation - 2026-11-18

The current continuation adds the supplied Lens artwork and native acceptance probes, fixes Lens capture ordering and provider route guards, introduces transient sidecar ownership and opt-in visible-page capture, and hardens immutable packaging. The authoritative per-file inventory and hashes relative to the verified 135-file continuation checkpoint are in `validation/overhaul-unreleased/acceptance-20261118-110332-75315e/changed-files.json`. Generated profiles, console reports, screenshots, archives and binaries are evidence rather than application source. Existing earlier modifications are not attributed anew. See `ACCEPTANCE-REPORT.md` for exact verification scope.
