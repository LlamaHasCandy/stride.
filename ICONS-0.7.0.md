# Stride 0.7.0 icon handoff

**The user supplies the new artwork.** This overhaul centralizes existing paths and preserves the Stride logo. On 2026-11-18 the user explicitly supplied and requested the root Lens artwork; its original dark/light PNGs are embedded byte-for-byte in `assets/lens-icons.js` and selected by `src/icons.js`. Other replacement artwork remains for the user to supply.

## Registry and replacement contract

`src/icons.js` exports `StrideIcons.create(name, family)` and `StrideIcons.names(family)`. Returned SVG elements use `currentColor`, decorative `aria-hidden` and `focusable=false`. Interactive controls retain their own accessible names/tooltips. There is no SVG markup injection from user input.

Families:

- `browser`: existing toolbar/navigation/sidebar/menu glyphs, plus semantic aliases `extensions` and `passwords`. `lens` uses the supplied dark/light PNGs when available, with the previous search glyph as fallback.
- `profile`: the six existing in-browser avatar paths.
- `chooser`: the six existing startup-avatar paths. The old mountain differs slightly from the in-browser version; both are intentionally preserved for now.
- `caption`: minimize, maximize, restore and close, with the original 12×12 viewBox.

Browser/profile/chooser artwork should normally use a **24×24 SVG viewBox**, monochrome strokes or intentional fills, without embedded raster images, scripts, external references or fixed theme backgrounds. Current browser display size is 16–18 CSS pixels, with 24–32 pixels for larger avatars. Preserve the existing 1.65 stroke appearance until replacement designs are supplied. Caption glyphs should remain crisp at 12 CSS pixels, with accessible button hit targets separate from the artwork.

## Inventory

| Area | Registry names / current source | Typical display size | User artwork needed |
| --- | --- | --- | --- |
| Navigation/address bar | `back`, `forward`, `reload`, `search`, `shield`, `star` | 17–18 px | Unified navigation, reload/stop, site-security and bookmark states |
| Toolbar | `sidebar`, `split`, `command`, `menu`, `lens`, `extensions` | 17–18 px | Distinct Lens/capture and extension icons; consistent panel/command icons |
| Tabs | `close`, `plus`, `pin`, `reload` | 14–18 px | Close/new/pin/loading states |
| Tab groups | Existing label and color dot; `chevron` | 12–16 px | Optional group/expand glyphs |
| Vertical sidebar | `sidebar`, `plus`, `chevron`, `folder`, `grid` | 17–18 px | Collapse/expand, workspace and tab organization |
| Spaces | `folder`, existing color identity | 17–18 px | A clear workspace glyph if desired |
| Settings | `settings`, `grid`, `shield` | 17–18 px | Distinct appearance, performance and privacy glyphs; current performance alias is generic |
| Downloads | `downloads`, folder/text action buttons | 17–18 px | Download, pause, resume, cancel, open file, show in folder |
| Bookmarks | `star`, `folder`, `pin` | 17–18 px | Bookmark/folder/add/edit states |
| History | `history` | 17–18 px | History/recently closed/clear |
| Profiles | `profile` / `chooser`: `orbit`, `mountain`, `leaf`, `wave`, `bolt`, `star` | 24–32 px | Six coordinated avatars and a generic profile/switcher icon |
| Extensions | `extensions` currently aliases `grid` | 17–18 px | Distinct extension, pin, permissions and compatibility states |
| Password manager | `passwords` currently aliases `shield`; some labeled actions | 17–18 px | Key/lock, reveal/hide, copy, generate, import, backup/restore |
| Private mode | `private` | 17–18 px | Recognizable private indicator preserving purple/indigo styling |
| Stride Lens | `lens` currently aliases `search`, `close`, text capture/retry controls | 17–18 px | Capture/region, retake, retry, provider, upload/cancel states |
| Command palette | Existing action/space/tab/bookmark glyphs | 17 px | Coordinated command/result-type icons |
| New-tab customization | `settings`, `plus`, `close`, existing preview glyphs | 18–24 px | Wallpaper, upload, gradients, layout, shortcuts, reset/apply |
| Window controls | `caption`: `minimize`, `maximize`, `restore`, `close` | 12 px | Crisp caption assets in the 12×12 coordinate system |
| Missing website favicon | Existing `grid` fallback | 16–18 px | Neutral website/globe fallback; real favicons remain website-owned |

Current glyph paths are in one registry. Shared callers are `src/shell.js`, `src/product-ui.js`, `src/profile-chooser.js` and helpers consumed by Settings, Lens, the palette and new-tab UI. Both production embedding and Chromium/chooser harnesses load that registry first. Avoid reintroducing isolated hardcoded paths when adding future controls.

## Branding assets kept separate

- `stride.ico`: current executable concept icon; retained unchanged.
- `assets/stride-icon.rgba`: existing 48×48 native window icon; retained unchanged.
- `assets/stride-icon.js`: existing embedded browser identity image; retained unchanged.
- `assets/airflight.ico` and `assets/icon.js`: historical assets, not the current shell icon registry. Do not blindly rename or overwrite archived assets.
- Real website favicons and favorite icons are not Stride artwork and do not belong in this replacement set.

No oversized logo was added to the new-tab wordmark. Executable resource verification compares actual embedded icon payloads with the unchanged root ICO. Visual/native acceptance of the final user-designed assets belongs to the separate 0.7.0 scope.
