# Dark Souls III Overlay (offline, read-only)

A Rust overlay injected into an **already-running** `DarkSoulsIII.exe`, in read-only tracking mode. It displays a customizable dashboard — IGT, deaths, NG+, boss counters, progression items and upgrade materials — plus checklists and Real-bosses with randomizer support.

![Dark Souls III Overlay](docs/overlay.png)

> **Offline, read-only.** Trackers do not change game flags or game data. No anti-cheat bypass.

> **Development note.** Adapted from [ER DynamicOverlay](https://github.com/Sully-/ER_DynamicOverlay) by Sully and contributors, with LLM assistance and user-reported in-game tests.

> **Project version:** V1.0.0 — **App Ver. 1.15.2 / Regulation Ver. 1.35**. DS3 Static Item and Enemy Randomizer v0.4.1 tested on randomized seeds.

> 🇫🇷 Une version française de ce document est disponible : [README_FR.md](README_FR.md).

---

## Table of contents

**User guide**
- [Quick start](#quick-start)
- [Warnings](#warnings)
- [Installation](#installation)
- [Configuration (`ds3_overlay.toml`)](#configuration-ds3_overlaytoml)
- [The dashboard: tiles, tracking modes and metrics](#the-dashboard-tiles-tracking-modes-and-metrics)
- [Checks panel (randomizer-aware)](#checks-panel-randomizer-aware)
- [Real-bosses panel](#real-bosses-panel)
- [Challenge mode](#challenge-mode)
- [Layout editor](#layout-editor)
- [Troubleshooting](#troubleshooting)

**Technical reference**
- [Architecture](#architecture)
- [Layout format (reference)](#layout-format-reference)
- [Available metrics (reference)](#available-metrics-reference)
- [Game data (tables)](#game-data-tables)
- [Icons](#icons)
- [Development](#development)
- [References](#references)
- [License](#license)

---

# User guide

## Quick start

If a compiled Windows package is available in this repository’s **Releases** tab, download and extract it. Otherwise, obtain the source from GitHub and follow [Build from source](#build-from-source).

### 1. Launch Dark Souls III offline

Start the game offline and keep it running, preferably with a character loaded.

### 2. Run the overlay

Keep the following files together in the build output directory:

| File / directory | Purpose |
|---|---|
| `ds3_overlay_injector.exe` | Launcher |
| `ds3_overlay.dll` | DX11 overlay |
| `ds3_overlay.toml` | Configuration |
| `layouts/` | Dashboard presets: `dashboard.toml` and `french_challenge.toml` |
| `tables/en/`, `tables/fr/` | Localized boss, region and check tables |
| `assets/icons/` | Item icons |
| `companion/ds3_checks_extractor.exe` | DS3 randomizer extractor |
| `companion/ds3_checks_extractor.pdb` | Extractor debug symbols |
| `layout_editor.html` | Standalone visual editor |
| `challenge_state.toml` | Runtime challenge records, when applicable |

Run `ds3_overlay_injector.exe --dry-run` in a terminal, then the injector without arguments if the check succeeds. The overlay appears in-game (default: top-right Minimalist HUD). Run the injector again after a game restart, never twice in the same process.

**Default hotkeys** (defined in `ds3_overlay.toml`):

| Key | Action |
|---|---|
| F6 | Checklist: 17 major key-item locations |
| F7 | Boss checklist: 25 encounters, regional or global |
| F8 | Cycle HUD sections (Minimalist / Extended) |
| F9 | Hide or restore the overlay |
| F10 | Real-bosses: actual identities, without locations |

F6, F7, F10 and the Extended layout are mutually exclusive: opening a panel closes the others and selects Minimalist.

### 3. Customize your dashboard

Open `layout_editor.html`. Both sections start with an empty 8×1 grid. Import either supplied preset to edit it, or create a new dashboard, then export `layout.toml`.

### 4. Tweak appearance and behavior

Edit `ds3_overlay.toml` beside the DLL. `anchor`, `offset_x`, `offset_y` control position; `icon_size` controls icon size. Layout style settings take precedence over `scale` and `text_size`.

## Warnings

- **Offline only**: no multiplayer support.
- **Read-only tracking**: not a trainer and does not change the game seed.
- Documented injection (`LoadLibraryW` via `CreateRemoteThread`), no protection bypass.
- Back up saves and completely close the game before replacing the DLL.
- Other game versions, mods and arbitrary seeds are not guaranteed.

## Installation

### From a GitHub release (when available)

Requirements: Windows x64, Dark Souls III offline, App Ver. 1.15.2 / Regulation Ver. 1.35. Download a compiled package from **Releases** when available, extract the complete folder and follow [Quick start](#quick-start).

### Build from source

Clone the repository or download its source archive using **Code → Download ZIP**. A source archive does not include a precompiled DLL. Install Rust stable with the x64 Windows MSVC toolchain (Rust 1.85+ is the declared workspace minimum; use current stable), and Visual Studio C++ Build Tools with Windows SDK.

#### Standard build

From the extracted project root in PowerShell:

```powershell
cargo build --release
```

With a native x64 MSVC target, outputs are in `target/release/`. An explicit `--target x86_64-pc-windows-msvc` uses `target/x86_64-pc-windows-msvc/release/`.

#### Developer build

```powershell
.\build.bat
```

Outputs are in `dist/`. This enables the additional F6/F7 diagnostics (Pickup flag, Challenge, Ring Tracker, Item Tracker and Region diagnostic), including dev exports. The standard build keeps normal trackers and the optional debug window, but not those development panels.

The build bundles the editor's CSS, scripts and catalog into HTML; source assets remain modular. The goods registry is embedded in the DLL, not copied into a fresh output directory. No plugin binaries or plugin directory are generated. Both builds stage the companion EXE and PDB.

### Advanced injector (command line)

Open a terminal in the runtime directory:

```powershell
.\ds3_overlay_injector.exe --dry-run
.\ds3_overlay_injector.exe --dll ".\ds3_overlay.dll"
```

Only inject after the first command succeeds. An explicit DLL location can be passed with `--dll "D:/DS3Overlay/ds3_overlay.dll"`. No process-ID argument is implemented.

Before updating, back up your active config, layouts, tables, icons and challenge records. The build preserves existing config, tables, layouts and assets; generated editor HTML and companion binaries are refreshed. To migrate from an older checklist, replace both active localized checks tables with the new 17-row versions after backing up custom changes. F7 scaling names also come from the active boss tables. Back up before `cargo clean`.

## Configuration (`ds3_overlay.toml`)

Edit the active `ds3_overlay.toml` next to the DLL. Place root keys before TOML tables such as `[challenge]`. The defaults below refer to the **shipped configuration**, not necessarily to code fallbacks when keys are absent. Optional examples are commented in the supplied file. Most changes reload about every two seconds; malformed edits retain the last valid configuration.

### Appearance & position

| Option | Type | Shipped default | Description |
|---|---|---|---|
| `overlay_visible` | bool | true | HUD visibility at startup |
| `show_debug` | bool | false | Optional debug window |
| `keep_overlay_focus` | bool | true | Permit overlay input capture for interacting with panels |
| `anchor` | enum | "top-right" | top-left, top-right, bottom-left or bottom-right |
| `offset_x`, `offset_y` | px | 16.0, 16.0 | Anchor offsets in pixels |
| `scale`, `text_size` | number | 1.0, 18.0 | Fallbacks if layout style does not specify these |
| `icon_size` | px | 24.0 | Reference icon size |
| `gray_tint` | 0–1 | 0.40 | Dim tint of incomplete items |
| `use_item_icons` | bool | true | Enable PNG item icons |
| `icons_dir` | path | omitted | Default assets/icons; restart after changing |
| `layout_file` | path | "layouts/dashboard.toml" | Active dashboard |
| `default_layout_section` | string | "minimalist" | Initial HUD section |

### Hotkeys

| Option | Type | Default | Description |
|---|---|---|---|
| `layout_section_hotkey` | string | F8 | Cycle HUD sections |
| `boss_panel_hotkey` | string | F7 | Toggle the boss checklist |
| `checks_panel_hotkey` | string | F6 | Toggle the checks panel |
| `hide_all_hotkey` | string | F9 | Show/hide the overlay |
| `real_bosses_panel_hotkey` | string | F10 | Toggle Real-bosses |

### Boss, checks & Real-bosses panels

| Option | Type | Default | Description |
|---|---|---|---|
| `boss_panel_visible` | bool | false | Open F7 at startup |
| `boss_panel_scope` | enum | all-regions | all-regions or current-region |
| `boss_panel_expand_all_regions` | bool | false | Expand all F7 regions |
| `boss_panel_layout` | string | — | Geometry x, y, width, height |
| `boss_locale` | string | auto | Steam game language, or en/fr |
| `checks_panel_visible` | bool | false | Open F6 at startup |
| `checks_panel_scope` | enum | all-regions | all-regions or current-region |
| `checks_panel_expand_all_regions` | bool | false | Expand all F6 regions |
| `checks_panel_layout` | string | — | Independent F6 geometry |
| `real_boss_panel_visible` | bool | false | Open F10 at startup |
| `real_boss_panel_layout` | string | — | Independent F10 geometry |
| `data0_path` | path | — | Data0.bdt for the active seed |
| `checks_extractor_path` | path | — | DS3 extractor path |

Use `current-region` to restrict F6/F7 to the detected region. Opening a panel selects Minimalist. At startup, when several visibility options are true, F10 takes precedence over F7, then F6. Empty hotkey strings disable bindings. The language option applies to the data tables and Real-bosses identities; `auto` reads Steam game language when available, with manifest and English fallback. Set `en` or `fr` to override. The editor has a separate language selector.

Optional panel placement (pixels or percentages, negative positions anchor to the opposite edge):

```toml
# boss_panel_layout = "-5, 10, 25%, 92%"
# checks_panel_layout = "5, 10, 25%, 92%"
# real_boss_panel_layout = "-5, 10, 25%, 92%"
```

### Randomizer, logging and plugins

```toml
# data0_path = "C:/.../ModEngine2/mod/Data0.bdt"
# checks_extractor_path = "companion/ds3_checks_extractor.exe"
log_enabled = false
# log_level = "debug"

[plugins]
enabled = true
dir = "plugins"
disabled = []
```

The optional extractor path defaults to the companion executable (with adjacent executable fallback). Logging settings apply at injection; supported levels include error, warn, info, debug and trace, and RUST_LOG overrides the filter. Plugins require an explicitly enabled trusted registry; no plugins or plugin shortcut are shipped. Restart after changing plugin or asset configuration.

### `[challenge]` block

See [Challenge mode](#challenge-mode) for the full rules and PB/TRIES tiles.

## The dashboard: tiles, tracking modes and metrics

The HUD is layout-driven: each tile occupies one or more grid cells.

### Tile kinds

| Kind | Purpose |
|---|---|
| metric | Counters, timing, group progress, personal best |
| item | Inventory, permanent progression, equipment or gesture |
| label | Custom static title or text |

### Item tracking modes

| Mode | Behavior |
|---|---|
| Quantity | Titanites and gems: current inventory quantity |
| Progress | Estus / bone shards: held + used |
| Owned / used | Cinders, coals, keys: permanent state where the flag is confirmed |
| Equipped | Malus rings: highlight when equipped |
| Gesture | Path of the Dragon: gesture ownership, not a location pickup |

Tracked goods include 11 Estus shards and 10 Undead Bone shards (held + used), 4 Cinders of a Lord (held/placed), 4 forge coals (held/given), 14 progression items (11 with confirmed use flags), six titanite materials, 16 infusion materials and nine malus rings. Path of the Dragon is a separate gesture tile, not a location check. Ring tiles indicate currently equipped status. Item icons hide textual states when present; numeric quantities remain visible. Missing icons leave a readable state. Permanent tracking uses the available verified flags, without counting held and used twice. Not every progression object has a verified permanent use flag.

### Sections

Minimalist displays the core run counters; Extended adds boss splits and item progression. Two presets are provided in [layouts/](layouts/):

| Layout | Minimalist | Extended |
|---|---|---|
| [dashboard.toml](layouts/dashboard.toml) (default) | 8×1 · 5 tiles | 8×8 · 56 tiles |
| [french_challenge.toml](layouts/french_challenge.toml) | 9×1 · 6 tiles | 9×9 · 66 tiles |

To select the French Challenge preset, set the following at the top level of `ds3_overlay.toml`:

```toml
layout_file = "layouts/french_challenge.toml"
```

Enable and configure `[challenge]` separately if you want to track attempts and records. Neither preset is loaded automatically in the editor.

## Checks panel (randomizer-aware)

### How to use it (the basics)

- **F7 Boss panel:** 25 encounters (19 base, 6 DLC); regional grouping, location tooltips and scaling level prefixes from the boss tables. In Randomizer, this tracks original encounter locations, not replacement identity.
- **F6 Checklist:** 17 locations corresponding to major key items in the Randomizer v0.4.1 hints list. It records cleared locations, not necessarily the actual randomized item acquired. The default list excludes Grave Key, the four coals, Transposing Kiln and Path of the Dragon; the HUD can still track these items.

### Vanilla (no mods): nothing to do

Leave `data0_path` and `checks_extractor_path` commented. F6 uses vanilla pickup flags; F10 lists vanilla bosses. F6 and F10 show Vanilla Checklist / Vanilla Real-bosses mode labels.

### With the Randomizer (thefifthmatt)

For [DS3 Static Item and Enemy Randomizer](https://github.com/thefifthmatt/SoulsRandomizers/tree/master/DS3Randomizer) v0.4.1 point `data0_path` at the exact seed's file, not Elden Ring's regulation.bin:

```toml
data0_path = "D:/DS3/Randomizer/Data0.bdt"
# checks_extractor_path = "companion/ds3_checks_extractor.exe"
```

F6 resolves available acquisition flags from Data0; F10 resolves identities from the matching `map/mapstudio/` and `event/` directories beside Data0. No spoiler log is needed. The game must actually load those files. When the source changes, the overlay reloads asynchronously without reinjection; this does not change the running game's seed. Unknown or invalid mappings remain unknown (`?`), never guessed from vanilla. F6/F10 show Randomizer Checklist / Randomizer Real-bosses when configured, with unavailable information when relevant. The extractor runs as a regular process: use only trusted binaries.

Completion is based on encounter flags; future/custom presets are not guaranteed.

## Real-bosses panel

**F10 Real-bosses:** 25 unscaled encounter names in Vanilla; 29 boss/phase identities in Randomizer, without locations or scaling. Four double encounters share their completion flag: both rows count after the full encounter is defeated, not at phase transition.

F10 is independent of F7: the list is alphabetical, without location hints. Configure startup visibility and geometry using real_boss_panel_visible / real_boss_panel_layout. Source files must match the active seed; unrecognized identities stay unknown.

## Challenge mode

### Configuration (`[challenge]`)

Optional PB and TRIES tracking, disabled by default. In the config:

```toml
[challenge]
enabled = true
budget_metric = "deaths"
budget_max = 0
start_flag = 0
```

| Option | Type | Default | Description |
|---|---|---|---|
| enabled | bool | false | Enable tracking |
| budget_metric | string | deaths | Budget metric |
| budget_max | integer | 0 | Budget limit |
| start_flag | integer | 0 | Automatic NG+0 start; otherwise observed transition |

### Metrics

| ID | Label | Meaning |
|---|---|---|
| pb | PB | Max or min record, as configured by the tile |
| nbtries | TRIES | Displayed attempts starting at 1 |

### Typical deathless run (budget_max = 0)

| Event | PB | TRIES |
|---|---|---|
| Fresh run, no history | 0 | 1 |
| Kill 1 boss without dying | 1 | 1 |
| First death | 1 (frozen) | 2 |
| Further deaths in this run | 1 | 2 |

### Enabling in-game

Add PB (`pb`, with `pb_metric = "bosses"`, `pb_mode = "max"`) and TRIES (`nbtries`) tiles to either HUD section in the editor. TRIES starts at 1. In max mode the best source metric is recorded while the budget is respected; in min mode the lowest source value at the budget goal is retained. The tracker pauses for unknown game state; NG+0 is supported, not later cycles. A nonzero start flag requires observing its transition. The supplied French Challenge preset can be selected via layout_file; there is no separate Challenge section. Records persist in `challenge_state.toml`; back up before resetting or changing rules.

## Layout editor

![Layout editor](docs/layout-editor.png)

Open `layout_editor.html` in the output directory using a browser (no server required). In source, keep `layout_editor_assets/` beside it. The editor starts with two empty 8×1 grids (Minimalist and Extended, 0 tiles each). Use **Import** to load either supplied preset or your own layout, or start from scratch. Drag/resize tiles, adjust grid, colors, font size and labels, then export the layout as `layout.toml` (the default section must contain at least one tile). Copy it to the layouts directory and either rename it to dashboard.toml or set layout_file to the new path in ds3_overlay.toml. The preview uses simulated values, not the live game. Game shortcuts are configured directly in ds3_overlay.toml. Back up your files. New icons and fonts require a restart.

**Fonts:** global [style].font, per-tile override, system font search (compatible Chromium and permission), and local .ttf/.otf/.ttc preview. Place external font files in fonts/ beside the DLL, set the path in the layout, and restart the game.

## Troubleshooting

| Problem | Check |
|---|---|
| Injector cannot find game | Launch DS3 offline first; validate with --dry-run |
| Already loaded / protected process | Do not force injection; close game or use offline mode |
| LNK1104 on long build path | Use a short project path; the companion cache is isolated under target/companion-build |
| No icons | Check active assets/icons directory and tile keys; restart after adding PNGs |
| Wrong language | Set boss_locale to en or fr; check active tables; auto falls back to English |
| Randomized checks unknown | Verify actual matching Data0 and companion EXE; unknown flags are not guessed |
| Real-bosses unavailable | Verify matching mapstudio and event siblings; unsupported identities remain unknown |
| Challenge shows --- | Enable challenge, use a supported NG+0 run and check valid save data |
| Changes not reflected | Edit the runtime copy, not the source copy; wait for reload or restart if required |

### Logs and diagnostics

Enable logging before reinjection when investigating. `logs/ds3_overlay.log` records DLL diagnostics, `logs/ds3_injector.log` records injector results, and `logs/ds3_overlay_panic.log` may contain panic details. The `build.bat` compilation log is `build.log`. Development exports can contain seed spoilers; do not share them with blind challenge participants.

# Technical reference

## Architecture

| Project | Role |
|---|---|
| crates/ds3_overlay_common | Config, layouts, shared types, logging |
| crates/ds3_overlay_dll | DS3 game-state reader, trackers, DX11 HUD via hudhook |
| crates/ds3_overlay_injector | x64 offline LoadLibraryW injector |
| companion/ds3_checks_extractor | Data0 item-lot data and map/event parsing |
| crates/ds3_overlay_plugin_api, sdk/ | Optional native plugin interfaces |
| layout_editor_assets/, tools/ | Modular editor, catalog generator, checks |

## Layout format (reference)

Example standalone layout (coordinates are zero-based; avoid overlap):

```toml
default_section = "minimalist"
[grid]
columns = 8
unit_size = 48.0
gap = 2.0
border_radius = 6
window_padding = 8
[style]
scale = 1.0
text_size = 18.0
window_bg = [12, 12, 18, 166]
border_default = [100, 100, 110, 200]
border_complete = [60, 200, 90, 255]
tile_bg = [12, 12, 18, 180]
# font = "Consolas"
# font = "fonts/Custom.ttf"
label_scale = 0.65
value_scale = 1.15

[[section]]
name = "minimalist"
[[section.tile]]
kind = "metric"
metric = "bosses"
label = "BOSS"
show_max = true
col = 0
row = 0
[[section.tile]]
kind = "item"
key = "path_of_the_dragon"
col = 1
row = 0
```

Style colors are RGBA integers (0–255). Use the editor for full options. Item keys come from the goods registry, with gesture and boss entries also supported. The source `tables/goods.toml` is embedded; an optional runtime override is possible. Canonical flags and region keys must agree between EN/FR data tables.

**Fields per tile kind:**

- All: col, row, w/col_span, h/row_span, show_border, optional font.
- metric: metric, label, show_max, max (auto or positive integer), optional icon; pb_metric/pb_mode for PB.
- item: key, optional icon. DS3 tracking is automatic by item type; legacy historic/track_equipped fields do not activate a new policy.
- label: label, optional icon.
- Flat [[tile]] format is supported too; it forms an implicit default section.

Sections require distinct nonempty names; tiles must not overlap and must fit the grid. Per-tile fonts use `font = "Arial"`; omitted or blank uses the layout font.

## Available metrics (reference)

| ID | Meaning |
|---|---|
| igt | In-game time (HH:MM:SS) |
| deaths | Death count |
| ng_cycle | NG+ cycle |
| bosses / bosses_base / bosses_dlc | Encounter counts (25 / 19 / 6) |
| estus_shards / bone_shards | Total held + used (11 / 10) |
| cinders / coals / keys | Confirmed group progress (4 / 4 / 11) |
| pb / nbtries | Challenge personal best / displayed attempts |
| status | Current sampled game status |

Item keys can also be used as metrics. There are no built-in checks-count, phase-specific completion, version, character, soul level or souls metrics in this release. Localized data and permanent tracking use the existing audited offsets and flags; no new mapping was inferred for the stable promotion.

## Game data (tables)

### Bosses — `tables/<lang>/bosses.toml`

25 entries per language (19 base + 6 DLC). Each [[bosses]] defines name, region, flag and dlc; region_name and place are optional. Numeric name prefixes are supplied scaling levels, not dynamically calculated. Active tables reload; vanilla F10 removes the prefixes.

### Checks — `tables/<lang>/checks.toml`

| Field | Description |
|---|---|
| region / region_name | Canonical region key / optional display name |
| name / place | Display name and optional location hint |
| dlc | DLC marker |
| dynamic | Resolve via Data0 if true |
| flag | Fixed flag for a static check |
| vanilla_flag | Acquisition flag in vanilla for a lot |
| lot_id | Stable ItemLotParam row ID |
| shop_flag | Verified shop flag |
| related_lot_ids / randomizer_lot_groups | Related lot groups and audited variants |
| continuation_end | Bounded allowed contiguous group |
| unresolved | Intentionally unknown check |

The companion reads Data0 in the background; temporary reports are removed after reading. No permanent per-seed flag cache is shipped. Invalid dynamic flags do not fall back to vanilla.

### Regions — `tables/<lang>/regions.toml`

Map / PlayRegionID associations for subregion classification. Preserve canonical keys between EN and FR.

### Goods — `tables/goods.toml`

55 goods grouped by [[groups]] / [[groups.items]]; Path of the Dragon is a separate virtual entry. The registry is embedded in the DLL and not copied to fresh runtime folders; an external override is supported.

| Field | Description |
|---|---|
| Group kind / name | Tracking type and group title |
| id | DS3 item ID |
| key | Stable tile identifier |
| name | Display name |
| target | Optional display cap |
| flag | Optional verified use/deposit/donation flag |
| storage | primary or combined for custom IDs |
| file | Optional PNG filename |

Cinders, coals and keys use verified flags and inventory; other groups have their own policy. Never guess new flags.

## Icons

PNGs are stored in `assets/icons/`, named after the key or file in the goods registry. A tile may override its icon with icon (no extension). Keep use_item_icons = true. The 56 supplied PNGs include Path of the Dragon. Completed item icons stay in color; incomplete ones are dimmed. Missing icons leave readable state text. Restart after adding icons. Game artwork remains subject to its own rights.

## Development

Regenerate editor catalog with `python tools/gen_layout_catalog.py` after source table or icon changes. Run `python tools/check_release.py` (Python 3.11+ and Node) for static data and editor checks. Rust tests on Windows: `cargo test -p ds3_overlay_common -p ds3_overlay_dll -p ds3_overlay_injector`.

## References

- [ER DynamicOverlay](https://github.com/Sully-/ER_DynamicOverlay) — upstream project and documentation structure
- [hudhook](https://github.com/veeenu/hudhook) — DirectX and ImGui hook
- [SoulsRandomizers](https://github.com/thefifthmatt/SoulsRandomizers/tree/master/DS3Randomizer) — DS3 Randomizer
- [Smithbox](https://github.com/vawser/Smithbox) — DS3 data and resources
- [Steamworks ISteamApps](https://partner.steamgames.com/doc/api/ISteamApps) — game language

## License

Based on [ER DynamicOverlay](https://github.com/Sully-/ER_DynamicOverlay) by Sully and contributors. DS3 adaptation uses [hudhook](https://github.com/veeenu/hudhook), ImGui and Rust. Code under AGPL-3.0-only; see [LICENSE](LICENSE). Game icons provided by the user for testing remain subject to their own rights; distribute artwork only if authorized. Dark Souls III is not affiliated with this project.