# Password integration and security acceptance

This document describes the unreleased implementation, its evidence and its limits. It is not a claim of a complete security audit or universal website compatibility.

## Existing storage retained

Stride already used per-profile `vault.sqlite3` and `vault-key.dpapi`. Credentials are authenticated AES-256-GCM encrypted records in SQLite, including their website, username, password, folder and notes. Existing CNG randomness, nonce ledger and vault/record authentication data remain in use. Windows DPAPI protects the encryption key. No second password database or native WebView2 password store was enabled.

This is **record encryption**, not whole-database encryption. SQLite schema, record IDs, ciphertext sizes and other structural metadata remain visible. Same-account recovery requires the matching database/key and the supported Windows DPAPI context. It does not protect against malware already acting as the same logged-in user. Backup/restore preserves encrypted files, verifies their integrity and creates a recovery snapshot before replacement.

The normal-account synthetic storage test passed six checks, including DPAPI roundtrip, CRUD, plaintext absence in database bytes, deletion, backup/restore and independent profile vaults. Hello availability returned 0 (available). That is not evidence of an actual Windows authentication prompt. The managed Codex token still fails DPAPI separately; no authentication or encryption check was weakened to accommodate it.

## Integration design

[WebView2 Settings4](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2settings4) exposes the runtime's password-autosave and general-autofill switches. These do not provide a supported adapter into Stride's encrypted vault. General autofill is not password autofill. Stride therefore keeps the second native password store disabled.

The new integration is **off by default**, per profile. When enabled, the Rust host installs a narrowly scoped helper in a CDP-created isolated world in the HTTPS top-level frame. It uses `Page.getFrameTree`, `Page.createIsolatedWorld`, context-bound `Runtime.addBinding` and fixed `Runtime.callFunctionOn` operations, not a general website-to-shell action bridge. This follows the origin validation and narrow-message principles in [WebView2 security guidance](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/security).

- The host verifies execution-context ID, random document epoch, current native URL, active tab, profile/private state, HTTPS origin and opaque request token before accepting requests or filling.
- Credential matching uses exact origin, including scheme and port. Forms that post to a different origin, cross-origin frames, insecure pages and signup fields for existing-account fill are excluded.
- Trusted user activity is required before requesting account suggestions or capturing a submitted form. Website and username metadata can enter Stride's trusted consent UI; captured passwords stay in Rust-owned expiring candidates.
- Save is offered after a compatible submitted form disappears, or after a same-origin navigation where login fields are absent. This is a heuristic, not proof of successful authentication. The user must choose Save/Update; Not now and Never for this site are available.
- Matching-account updates preserve notes and organization. The consent UI identifies updates explicitly.
- Account selection queues Rust vault retrieval through the existing worker's Windows verification gate. After verification, tab/document/origin are checked again. The password is passed directly into the fixed isolated-world form operation, never into general shell state or an ordinary page credential API.
- Stride does not invoke form submission. Normal website input handlers still receive input events and may react according to that website's behavior.
- Navigation, changed tabs, expired candidates and cancelled sessions invalidate pending disclosure. Captured values use bounded buffers and expiry; native/JavaScript/COM copies cannot all be guaranteed erased from process memory.
- Private sessions cannot open this vault integration. Existing private storage and history rules remain in place.

Supported initial targets are simultaneous username/password HTML forms on HTTPS. Username-first flows, non-form editors, provider-specific sign-in widgets, passkeys, federated flows and cross-origin authentication require further design/testing. Manual vault management remains available.

## CSV and notes fixes

The bounded Rust parser still owns selected CSV bytes. A metadata-only preview, opaque approval token, expiry, explicit approval and cancellation now precede storage. Native file-dialog cancellation is an ordinary cancellation. Supported header mapping preserves notes; malformed/empty/unsupported exports return clear errors without logging contents. The original CSV is not deleted or copied to plaintext temporary exports.

Approval creates and verifies an encrypted backup, then inserts transactionally. Duplicate website/username pairs remain unchanged. Cancellation before commit rolls back unfinished inserts; a request to cancel cannot undo an already completed commit. Success, duplicate and skipped counts are returned by the backend. Opening or cancelling a preview does not open/create a vault, as checked by worker tests.

Editing existing credentials loads notes separately. If notes are unavailable, the update omits that field and Rust preserves the original. Only an explicit note replacement or clearing changes them. Editing no longer loses imported notes.

Browser exports remain consent-based. Official guidance reviewed includes [Chrome](https://support.google.com/chrome/answer/95606), [Firefox](https://support.mozilla.org/en-US/kb/export-login-data-firefox), [Edge](https://support.microsoft.com/en-us/edge/export-passwords-in-microsoft-edge), [Vivaldi](https://help.vivaldi.com/desktop/tools/import-and-export-browser-data/) and [Opera](https://help.opera.com/en/faq/). Chromium-family exported CSV formats are supported subject to actual headers. Direct decryption of another browser's credential store was not added. Brave/Opera GX export UI variations still need manual confirmation; use the browser's own password-export controls and import the resulting supported CSV.

## Evidence and remaining gates

| Test level | Result |
| --- | --- |
| Rust synthetic crypto/vault/policy/import/rollback/notes tests | Passed; exact totals in VALIDATION.md |
| Chromium shell/credential fixtures | Passed; recorded bridge does not exercise a live vault |
| User-run normal Windows DPAPI vault acceptance | Six checks passed; evidence preserved |
| User-run normal Windows isolated-world form probe | All 12 checks passed: secure context, hidden binding/helper, trusted metadata, real fill, no submit, capture/disappearance and origin change |
| User-run cookie/private-context API and owned cleanup probe | Passed; scope is native API isolation, not every website storage mechanism |
| Windows Hello/PIN consent, cancellation and full vault-to-website UI flow | **Still required** |
| End-to-end onboarding/later CSV import with actual native dialogs, restart and recovery | **Still required** |
| Native ARM64 execution | **Still required** |

Normal native evidence includes executable hashes. Later UI/policy refinements must not be represented as a full final-binary acceptance run. The unchanged isolated-world mechanism has native evidence; the full browser user journey does not yet have that evidence.

`scripts/test-native-overhaul.ps1 -Visible` runs synthetic workspace probes only. `scripts/test-interactive-acceptance.ps1` retains the narrower noninteractive storage check. Neither bypasses authentication, opens personal profiles or tests live user passwords. No personal profile was reset in this assignment.


### Verified native security and extension acceptance - 2026-11-18
The targeted normal-account retest at build-tools/release-acceptance-10e6ef357041438d9aad9d01deba58cb passed all selected checks: extension install 8/8, extension restart 13/13, Windows verification/vault-to-form 15/15. The user confirmed actual cancellation of the first Windows prompt and approval of the second. Denial left the form empty; approval filled the synthetic username/password in the isolated HTTPS form without submitting; explicit submission/capture and persistence passed. No authentication bypass or encryption fallback was used. Original failed first-run reports remain preserved.

Verified extension scope is the harmless local MV3 fixture: content scripts, runtime messaging to a service worker, chrome.storage.local with a persistent marker across application restart, options-page execution in its own extension origin, enable/disable/removal and profile/private fixture isolation. This does not establish Chrome Web Store installation, browser action popups/badges/activeTab, all extension APIs or physical ARM64 execution. The failure was resolved by leaving an extension's options document before disabling it; the original navigation failure is not hidden.

Together with the earlier normal-account CSV 11/11 and native UI 93+9 checks, these provide 149 scoped native passes across separate recorded runs. The exact main executable tested for those components was 92891ad86ad67dac6864804f05b2ed00a9aa3e3df4b07c6a6d1073ead67de007; extension retest executable 194e295a72ca3889955886ea9f579127676855f7ce2f4008221b76200e069d43. Later sidecar/automatic-capture changes require their own UI/live acceptance. Full browser password prompt/account-selection journeys, native picker imports and other live Lens providers remain separate manual coverage.
