# Stride extension compatibility — unreleased overhaul

Application version remains **0.6.1**. No store installer, CRX downloader, release publication or engine migration was added.

## Official capabilities investigated

The current Win32 [ICoreWebView2Profile7 reference](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2profile7) documents `AddBrowserExtension` for local **unpacked folders** and `GetBrowserExtensions`. These stable APIs were introduced in SDK 1.0.2210.55. The runtime starts an installed extension immediately, persists it per profile and does not copy its source folder. Modifying that folder causes removal. The documentation explicitly describes missing icon/badge/popup entry points.

[ICoreWebView2BrowserExtension](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2browserextension) supplies ID, name, enabled state, enable/disable and removal. It does not expose a host API for invoking `chrome.action.onClicked`, granting `activeTab`, reading action badges or hosting a Chrome action popup. A declared extension page is not equivalent to a browser action context.

Microsoft's [Edge extension API list](https://learn.microsoft.com/en-us/microsoft-edge/extensions/developer-guide/api-support) describes the full Edge browser. It is **not** a verified WebView2 compatibility list. Manifest V3 parsing/installation does not prove service-worker, content-script, storage, identity, payment, tabs or action compatibility.

Google's [Chrome Web Store agreement](https://developer.chrome.com/docs/webstore/program-policies/terms) describes distribution through that store; it does not establish a Stride distribution or redistribution entitlement. Google's [alternative installation documentation](https://developer.chrome.com/docs/extensions/how-to/distribute/install-extensions) describes Chrome-specific installation mechanisms. None supplies a documented WebView2 Web Store installation API. Direct store installation is therefore **not implemented**. This is a supported-mechanism finding, not a claim that every independently licensed extension is legally unusable in other browsers.

## Implemented improvements

- Retained Stride's fixed, profile-owned package copy and explicit permission review before native installation. Source folders remain unchanged. Each new version requires a fresh review; no silent update or permission escalation is implemented.
- Existing encrypted-vault and privileged shell boundaries remain separate: shell and chooser environments disable extensions; normal website profiles enable them; private contexts disable them. Browser pages have no general Stride shell action bridge. Native messaging and debugger permissions are rejected during package review, including optional declarations.
- Management shows declared author, description, version, manifest version, required/optional permissions, background-worker/content-script declarations and popup limitations. These declarations are labeled as declarations, not compatibility results.
- Added an accessible Extensions toolbar menu and per-profile pinned **management shortcuts**, with native enable/disable, options and removal for reviewed packages. A pinned shortcut does not simulate an extension action. Popups, action events and badges remain unavailable.
- Unrecognized/runtime components are shown read-only and cannot be pinned, disabled or removed by Stride's normal controls. Only indexed packages that passed Stride's review flow receive management actions. This protects the two runtime entries observed in the native test. Older externally installed packages can be reviewed again from their legitimate source folder; Stride does not adopt unknown permissions silently.
- Options URLs are constructed in Rust from validated package metadata and installed IDs. UI-provided arbitrary options URLs are not accepted.

## Verification

| Capability | Evidence | Status |
| --- | --- | --- |
| MV3 synthetic package installation | User-run normal Windows native API probe | Passed |
| Native extension enumeration | Probe checks the synthetic ID, rather than assuming zero/one total entries | Passed |
| Disable and removal | Actual WebView2 callbacks and enabled-state query | Passed |
| Isolation between two fresh profiles | Synthetic extension absent from profile B | Passed |
| Runtime entries preserved by management UI | Rust metadata test and Chromium DOM test | Passed at those levels |
| Fixed-copy review, path checks, manifest metadata, permission rejection | Rust tests | Passed |
| Toolbar, pin/options action dispatch and private UI restrictions | Chromium DOM recorded bridge | Passed; native menu acceptance still needed |
| Persistence after runtime restart | Documented API behavior; not exercised by current native probe | Not verified |
| `chrome.storage`, content scripts, background service workers | Synthetic package declares `storage`; declaration is not execution | Not verified |
| Action popups, badges, `activeTab`, action events | No supported host entry point established | Not implemented |
| Chrome Web Store installation and automatic updates | No supported/authorized integration established | Not implemented |
| Native ARM64 execution | Release compiles; current host evidence is x64 | Not verified |

The initial probe falsely failed three checks because it assumed an empty profile had no extensions. Normal WebView2 profiles contained two runtime extension IDs. The corrected ordered ID-based probe passed all 11 checks. See `validation/overhaul-unreleased/normal-account-feature-probe.json`; the original failing output remains preserved separately.

## Architectural recommendation

Keep Wry/WebView2 for this scope. Obtain explicit requirements and platform evidence before promising Chrome-equivalent extensions. If full action UI and store compatibility become mandatory, evaluate a separate Chromium/CEF proposal covering Windows ARM64 support, extension API coverage, signed-package verification, licensing, browser security updates, distribution size and maintenance cost. Changing engines would not itself grant Chrome Web Store distribution rights. No disruptive migration was made here.


### Verified native security and extension acceptance - 2026-11-18
The targeted normal-account retest at build-tools/release-acceptance-10e6ef357041438d9aad9d01deba58cb passed all selected checks: extension install 8/8, extension restart 13/13, Windows verification/vault-to-form 15/15. The user confirmed actual cancellation of the first Windows prompt and approval of the second. Denial left the form empty; approval filled the synthetic username/password in the isolated HTTPS form without submitting; explicit submission/capture and persistence passed. No authentication bypass or encryption fallback was used. Original failed first-run reports remain preserved.

Verified extension scope is the harmless local MV3 fixture: content scripts, runtime messaging to a service worker, chrome.storage.local with a persistent marker across application restart, options-page execution in its own extension origin, enable/disable/removal and profile/private fixture isolation. This does not establish Chrome Web Store installation, browser action popups/badges/activeTab, all extension APIs or physical ARM64 execution. The failure was resolved by leaving an extension's options document before disabling it; the original navigation failure is not hidden.

Together with the earlier normal-account CSV 11/11 and native UI 93+9 checks, these provide 149 scoped native passes across separate recorded runs. The exact main executable tested for those components was 92891ad86ad67dac6864804f05b2ed00a9aa3e3df4b07c6a6d1073ead67de007; extension retest executable 194e295a72ca3889955886ea9f579127676855f7ce2f4008221b76200e069d43. Later sidecar/automatic-capture changes require their own UI/live acceptance. Full browser password prompt/account-selection journeys, native picker imports and other live Lens providers remain separate manual coverage.
