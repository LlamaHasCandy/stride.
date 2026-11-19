# Stride 0.6.1 storage additions

The canonical `%LOCALAPPDATA%/Stride` root, Stride.Browser Windows identity and verified AirFlight migration remain unchanged. Each profile's existing `profile.json` now stores `lens` provider/review/question preferences; absent preferences default to Google Lens. Password CSV imports use the SAME profile-owned `vault.sqlite3`, `vault-key.dpapi` and encrypted backup directories. No new vault format/database or plaintext import staging directory was added. The startup card chooser uses `Stride/StartupUI` for its metadata-only Wry UI environment, then exits before website environments are opened. Firefox import snapshots reuse the existing profile `ImportSnapshots` scratch directory and are removed after use. Source files are read-only, and user-selected exports are left untouched.

The executable/resource version is 0.6.1. Synthetic test data lives under project `build-tools`, and evidence under `validation/0.6.1`. No personal profile was reset, removed or modified in this update. Earlier storage/migration details follow.
# Stride 0.6.0 storage additions

The canonical root and verified legacy migration below are unchanged. The existing profiles.json catalog gains show_picker (default true for old catalogs). Each profile may now contain Extensions/Packages/<review-token>, Extensions/index.json and WindowRequests/*.json. Extension review snapshots are retained; URL mailbox entries expire after two minutes and valid consumed requests are removed only from that profile's owned queue. Benchmark/security/native-API probe data is isolated under project build-tools directories, not personal AppData. No personal data reset was performed.

The current executable/resource version is 0.6.0 with the same Stride.Browser AppID and icon. The 0.5.2 audit below remains the migration baseline; version-only references there are historical.
# Stride 0.5.2 Windows identity and storage audit

## Findings

The supported Rust/Wry application previously selected `%LOCALAPPDATA%\AirFlight`
when it found an older profile/catalog there. The separate archived CEF project
in `../browser in rust` hardcoded `%LOCALAPPDATA%\AirFlight Browser\CEF`.
Its existing `work-export/AirFlight Browser.exe` and
`artifacts/windows-x64/AirFlight Browser.exe` still contain that old code.
Deleting a directory does not update an executable that recreates it.

Read-only inspection found `Stride`, `AirFlight Browser/CEF` and the older
cache-only `AirFlight-Wry-Test/WebView2/EBWebView` in this account's LocalAppData.
No profile contents, cookies, passwords or encryption keys were printed. No
personal AppData was changed by this development session.

## Current paths

| Storage | Location relative to `%LOCALAPPDATA%\Stride` |
| --- | --- |
| Default profile and catalog | `profile.json`, `profiles.json` |
| Other profiles | `Profiles/<id>/` |
| Website cookies, cache, local storage, runtime settings | Active profile's `WebView2/` |
| Trusted browser shell runtime | Active profile's `UIWebView2/` |
| History, bookmarks, sessions, preferences, downloads metadata | Active profile's `profile.json` |
| Encrypted vault database and DPAPI key | Existing filenames within the active profile; copied unchanged |
| Uploaded new-tab assets, import snapshots, extensions, backups, diagnostics | Existing profile-relative paths retained |
| Temporary private storage | `Private/<session>/`, with existing ownership/cleanup rules |
| Archived CEF data | `LegacyCef/`, separate from WebView2 |

Actual downloaded files remain at the user's chosen locations. Their external
paths are not rewritten or moved. The root resolver is shared by profile creation,
switching, reset, child windows, caches, vaults and private-session cleanup.
`STRIDE_PROFILE_DIR` remains available for absolute isolated test directories;
overrides into legacy AppData roots or containing `..` are rejected.
`AIRFLIGHT_PROFILE_DIR` and `AIRFLIGHT_STARTUP_LOG` no longer select storage.
Build-wrapper environment variables and the audit script default are Stride-branded.

## Migration and recovery

Migration runs before the normal browser runtime starts. It recognizes `AirFlight`,
`AirFlight Browser` (Wry data if present) and `AirFlight-Wry-Test` under the same
LocalAppData directory. It requires other Stride/legacy host processes to close,
takes an exclusive migration lease, rejects links/reparse points, and compares each
copied file byte for byte. Nothing is decrypted or exported as plaintext.

- With no existing Stride directory, a complete legacy Wry root is staged,
  verified and published by directory rename. Existing profile IDs and selection
  are retained.
- With an existing Stride directory, current data and selection stay in place.
  Legacy Wry profiles become additional uniquely identified profiles, with
  `(migrated)` appended to their names. The catalog is committed last. A pending
  journal allows retry after an interrupted publication without duplicate profiles.
- Cache-only Wry stores are recovered as separate profiles. CEF data is preserved
  in `LegacyCef`; an existing different CEF store is retained and the old store is
  copied to `RecoveredData/cef`. CEF cookies/history cannot be converted into
  WebView2 sessions by renaming their directories.
- Source directories remain untouched as recovery copies. A receipt prevents
  repeated imports. Future launches of **this build** create only Stride-branded
  storage; preserved old source directories are not deleted. Old executables can
  still recreate or change their own legacy directories. Use the new Stride release.
- Locked files, invalid catalogs, differing staged files, disk/permission failures
  or a damaged journal stop migration with an error. Partial copies are retained
  for diagnosis. Close the old browser and retry ordinary lock failures. Do not
  delete a damaged journal or overwrite profiles blindly. Recovery from damaged
  staging should use a new empty destination after backing up both the source and
  current Stride tree. This migration requires enough disk space for verified copies.

`Stride.exe --migrate-storage` performs only identity/root initialization and exits;
it does not launch WebView2 or reset data. Prefer normal desktop launch. The
development session tested this command against synthetic LocalAppData fixtures,
not the personal directory. Live cookie login continuity and DPAPI unlock after
moving a real profile still need normal-account acceptance; byte equality alone
does not prove those runtime behaviors.

## Application identity and remaining old names

The current executable is `Stride.exe`, Cargo package `stride-browser`, window
class `StrideBrowserWindow`, AppUserModelID `Stride.Browser`, product `Stride`,
file description `Stride Browser`, version `0.5.2`. Its original icon is unchanged.
There is no installer/ProgID/default-browser registration in this repository to
migrate. No matching installed shortcut was found in the inspected Desktop,
Start Menu or pinned-taskbar shortcut locations. Existing external shortcuts must
target the newly packaged executable rather than an archived export.

Remaining AirFlight matches in compiled Wry sources are deliberate: fixed legacy
source names/receipt keys/process detection, migration error context/tests,
`airflight://` backward-compatible URL parsing, and private reader/PiP/location
script identifiers. These do not select a writable legacy root or label normal UI.
The source directory/workspace name, historical documentation, fixtures, ignored
`main.rs.before-polish`, frozen `preview/` HTML, unused `assets/icon.js` and
`assets/airflight.ico`, prior distributions and the archived CEF icon filename
remain historical names. Dependencies/vendor assets are not renamed.
The standalone rendering probe now uses Stride titles and `STRIDE_PROBE_DIR`;
it has no default AppData root and is not included in the browser package.

The CEF source now uses Stride titles, helper identity and `Stride/LegacyCef`, but
the archived backend has not been rebuilt or runtime-tested for this release.
Both delivered architectures use the existing supported Wry/WebView2 application.
