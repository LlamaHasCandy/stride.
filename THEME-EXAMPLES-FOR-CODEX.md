# Theme examples for Codex

This guide accompanies the optional Ember, Evergreen and Lavender palettes in `src/themes.json`. It is an implementation and testing reference, **not** permission to change unrelated Stride features or publish a release.

## Where the themes live

- `src/themes.json` is the authoritative built-in theme list, parsed by `src/themes.rs`.
- `src/themes-ui.js` renders preset choices and custom theme editing.
- `src/themes.css` styles the theme chooser.
- Accent color and new-tab wallpaper remain independent of browser themes.
- Themes apply to Stride's trusted chrome (toolbar, tabs, sidebar, internal pages), **not to website content**.

## Example: adding a built-in palette

Append an object with a unique lower-case ID and all eight color fields to `src/themes.json`:

```json
{
  "id": "evergreen",
  "name": "Stride Evergreen",
  "colors": {
    "background": "#0f201b",
    "surface": "#1a3028",
    "chrome": "#152820",
    "sidebar": "#152820",
    "text": "#e8f8ed",
    "muted": "#accabb",
    "border": "#355747",
    "hover": "#294637"
  }
}
```

The same shape is used by **Ember** (warm dark rose) and **Lavender** (soft light violet) in this branch. Do not invent extra keys: `Palette` currently defines exactly eight fields.

## Validation examples

Every color must be a six-digit `#RRGGBB` value. The existing validators require **at least 4.5:1** contrast for each of `text` and `muted` against each of `background`, `surface`, `chrome`, `sidebar` and `hover`.

Sample expected behavior:

| Input | Expected |
| --- | --- |
| Select "Stride Evergreen" | Browser chrome changes to green palette |
| Switch from Evergreen to system theme | Theme follows system appearance again |
| Set a wallpaper, then select Lavender | Wallpaper stays unchanged |
| Set custom accent, then select Ember | Accent stays unchanged |
| Enter `#123` as a custom theme color | Editor does not accept it as a valid color |
| Make `muted` almost identical to `surface` | Save is rejected for insufficient text contrast |
| Restart a profile after selecting Ember | Selected theme persists for that profile |
| Switch profiles | Each profile retains its independent theme selection |

### Commands from the repository root

```powershell
cargo test built_in_palettes_have_readable_text
cargo test custom_themes_roundtrip_and_reject_low_contrast_or_css_injection
```

The repository has a Windows-specific build wrapper documented in `OVERHAUL-REPORT.md`. If the installed toolchain cannot run these tests, report the blocker rather than silently marking them as passed.

## Codex acceptance checklist

1. Verify `src/themes.json` parses and contains unique IDs.
2. Run the existing Rust theme tests; record real pass/fail output.
3. Preview all eight presets in the native UI, including low-height layouts.
4. Test switching between dark/light/system appearances.
5. Verify profile isolation, persistence after restart, wallpaper preservation, and accent preservation.
6. Verify text contrast and focus visibility in the toolbar, sidebar, dialogs and Settings.
7. Avoid overwriting user-created custom themes or profile data.
8. Do not modify the default palette, bump the version, or publish an installer without separate approval.

A JSON/contrast check is **not** a substitute for native Windows visual and persistence testing.
