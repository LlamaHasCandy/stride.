# Stride 0.6.1 coverage update

| Area | Implemented | Verification / remaining |
| --- | --- | --- |
| Profiles | Searchable startup cards, avatars, create/select, saved show preference, matching Settings cards; native fallback retained | Chooser 8 DOM checks at two widths; real native fallback test passed; full desktop chooser/profile flow pending |
| Imports | Chrome/Edge/Brave/Vivaldi/Opera/GX/Firefox sources; unlisted-browser HTML/JSON/CSV exports | Synthetic discovery/SQLite/parser/merge/cancel tests; real source/account acceptance pending |
| Password CSV | Rust file chooser/parser, verified encrypted backup, transactional duplicate-preserving inserts | Parser and encrypted rollback/refusal tested; successful DPAPI-backed import not verified here |
| Lens | Drag-over-page crop, default Google, Bing/ChatGPT/Claude/Grok/Gemini choices, provider-site upload/question adapters, right results pane | Real synthetic PNG/File/DOM tests; native CDP and live authenticated providers need manual acceptance; no guaranteed AI Overview |

75 Rust tests and 202 shell DOM checks per size passed. No personal data reset. IMPLEMENTATION.md and VALIDATION.md contain exact scope and native limitations. Earlier sections below describe their named release.
# Stride 0.6.0 coverage update

| Area | This batch | Remaining / verification |
| --- | --- | --- |
| Startup profiles | Native picker before profile activation, remembered selection/show preference, explicit/private bypass | Real native selection/cancel/checkbox test passed; full desktop multi-profile flow still needs acceptance |
| Vault | Windows Hello/PIN gate for reveal/copy/restore, cancellation/timeout, prior encrypted format retained | Denial-before-open tested; actual Hello and DPAPI-backed recovery blocked here; capture/autofill not implemented |
| Extensions | Profile-owned staged review, permissions/icon/details/options and real native installation path | DOM/synthetic manifest tests; native API invalid-state failure; store/popups/full compatibility incomplete |
| Chrome import | Optional supported search engine and DNT preferences added to existing bookmark/history importer | Fixture/DOM tested; passwords/cookies/extensions and other settings excluded |
| Developer tools | Early CDP bottom/right DOM/console/responses/source/metrics panel | UI and geometry tested; native API probe failed; debugger/emulation/full profiler not implemented |
| Lens | Local viewport capture path, crop preview, explicit PNG Save, manual Google Images handoff | DOM export/confirmation/cleanup tested; native capture/API not verified; auto upload/providers unfinished |
| Normal windows | Expiring per-profile URL mailbox and focus/handoff | Synthetic queues tested; simultaneous same-profile windows remain unsupported |
| Privacy/resources | Existing controls retained; benchmark/security harnesses added | Secure DNS unavailable; 0-tab benchmark blocked before measurements; no performance savings claim |

64 Rust tests passed (known DPAPI unit explicitly excluded), and 174 DOM checks passed at each of four sizes. Both architectures built/icon verified, packaged migration passed23. Full native startup failed status9; API/private-cookie tests failed invalid state; synthetic DPAPI key protection failed. Details are in current VALIDATION.md. Historical coverage follows.
# Stride 0.5.0 specification coverage

| Area | Implemented | Evidence / remaining work |
| --- | --- | --- |
| Tabs/sidebar/Spaces | Exclusive layouts, hover overlay/persistent rail, shortcuts, groups/pins/restore, Space edit/color/remove with safe moves | Rust plus DOM tests; user confirmed earlier sidebar; multi-window ownership remains pending |
| New tab | Embedded original root wallpaper, requested defaults, profile-owned customization/favorites | PNG/default migration tests, offline DOM decode and preview; desktop restart acceptance pending |
| Chrome import | Profile/type choice, async snapshots, folders, de-duplication, partial reports/cancel | Real synthetic SQLite/JSON fixtures and DOM flows; passwords/settings/extensions excluded |
| Context menus | Native hit targets/commands, styled menus, submenus, keyboard, source viewer | Runtime APIs compile; descriptor/DOM/text-safety tests; native command execution acceptance pending |
| Setup | Eight steps, profile identity, appearance/layout/search/import/privacy/performance | DOM step/action checks; native fresh-profile walkthrough pending |
| Address/commands | Ranked local completion, keyboard selection/Tab, guarded provider suggestions, Ctrl+Shift+P | DOM network/keyboard checks; live provider compatibility pending |
| Profiles/private/vault | Existing isolated roots, private cleanup, encrypted manual vault and recovery | Existing tests retained; DPAPI success/cookie isolation still require desktop acceptance; no OS reauth/autofill |
| Extensions/tools/Lens | Existing unpacked extension manager; detached inspect | Store/permissions/options improvements, docked tools and Lens remain pending |
| Resources | Existing native safe sleep controls and actual process-memory readings | No comparative benchmark or savings claim; workload testing remains pending |
| x64/ARM64 | Release build/PE/DLL/icon pipeline retained | Current results are in VALIDATION.md; physical ARM64 acceptance separate |

See IMPLEMENTATION.md and VALIDATION.md for the exact current scope and observed release results. A UI recorder or compile result is not native runtime acceptance.