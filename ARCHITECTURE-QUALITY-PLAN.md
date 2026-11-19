# Stride 0.6.1 architecture update

The startup card UI is a short-lived, catalog-only Wry child process with native TaskDialog fallback; it exits before the selected website profile opens. Browser discovery extends the existing importer, not a second import engine. Firefox uses read-only SQLite snapshots, and unlisted browsers use explicit supported exports. Password CSV operations remain Rust-only and reuse the verified-backup/AES-GCM/DPAPI vault transaction path.

Lens now has per-profile provider preferences, viewport-correct local cropping, and provider-site adapters that use ordinary image-upload controls. AI submission waits for a new attachment and refuses existing/changed drafts. Provider hosts/routes/HTTPS/ports are restricted; no undocumented upload endpoint, image relay or API keys are introduced. These site adapters can break as providers change their interfaces. Their synthetic tests do not constitute a stable provider contract or live acceptance; maintain versioned fixtures and repeat normal-account tests for each provider before claiming compatibility.

The existing engine, profile leases, extension approach, early docked inspection tools and their known limitations remain. Historical architecture notes below are superseded only where this update explicitly changes behavior.
# Stride 0.6.0 architecture update

First shipped implementation increment: native pre-profile chooser; worker-side cancellable/timed Windows Hello gates; staged extension review/details/options; selected Chrome preference import; bounded local CDP inspection and Lens capture/crop/export; per-profile URL mailbox; owned-profile benchmark and security-readiness harnesses. Wry/WebView2 is preserved. Current implementation/validation notes take precedence over older pending statements below.

A profile still has one Rust metadata/session writer. The URL mailbox starts the coordination layer and prevents external launches from becoming competing writers; it does not implement simultaneous normal windows. Completing that feature requires a shared metadata owner plus per-window session records, or one process/event loop routing multiple windows to shared profile state, with conflict/exit/recovery tests. Do not remove the lease and allow independent writers.

The early docked panel uses real CDP requests/events, not a licensed Chrome DevTools frontend or fake engine results. Full debugger, element-picker and emulation/profiler work is separate. Lens provides local selection/export/manual provider handoff; automated uploads require a supported provider contract and explicit consent, not an undocumented endpoint presented as stable integration.

Direct store installation/full extension UI compatibility, Chrome password/cookie migration and per-profile Secure DNS remain unresolved. No engine migration is included. Any disruptive proposal must compare API support, licensing, security updates, ARM64, storage migration and measured startup/resources first. Native API/account acceptance failed in this managed session; source and fixture tests do not override that result.
# Stride architecture status - 0.5.0

Implemented on the existing Rust/Wry/WebView2 host: native overlay sidebar, tab shortcuts/session organization, favicon observation, embedded new-tab wallpaper/customization, selected-profile async Chrome bookmarks/history import, host-rendered native context menus, CDP source viewing, first-run preferences/profile identity, ranked address completion and safe Space editing/removal. Details and evidence are in IMPLEMENTATION.md and VALIDATION.md.

Context menus use WebView2 ContextMenuRequested, a deferral and SelectedCommandId; the shell displays native target-specific descriptors, and Rust validates the current request and enabled command before dispatch. The previous page-injected context script/IPC path has been removed. Reference: https://learn.microsoft.com/en-us/microsoft-edge/webview2/how-to/context-menus

One normal window currently owns each profile's Rust metadata/session lease. A second normal window requires coordinated session writes and cross-window state before it can safely share the profile. Its native menu command is disabled. Separate profile windows and private windows are existing functionality.

Existing extension APIs support unpacked directories and enable/disable/remove. Chrome Web Store installation and full Chrome extension compatibility are not implemented. A real permission/manifest/options layer still needs work. Docked tools need a licensed DevTools frontend, supported CDP transport and target isolation. The current native Inspect opens detached DevTools; the source viewer uses actual Page.getResourceContent and renders text.

Still pending: Windows user-presence authentication for the vault, verified user-account DPAPI migration/recovery, credential save/autofill after that verification, broader Chrome import, extension compatibility/permissions, docked DevTools, Lens, missing privacy/resource controls and repeatable performance benchmarks. Physical ARM64 and desktop cookie/privacy/runtime acceptance are separate from cross-compilation and DOM tests.

No rendering-engine migration is authorized. Any migration proposal must compare extension APIs/rights, security updates, ARM64 packaging, profile migration, startup and memory before a disruptive change. The earlier personal default reset already completed; use an isolated test profile for new first-run acceptance.