# Stream: shell

Branch `t3/design-kelvin-shell`. The stream owns `crates/app/src/main.rs`, `crates/app/src/shell/**` and `crates/app/src/theme/**`.

## State

The shell compiles without warnings and renders every scene. The engine is not wired: the shell reads view-model structs that `shell/mock.rs` fills from the `royalblue54L_feather` demo.

## How to see it

Build and snap with the script `D:/kelvin/shell-scratch/snap.sh <scene>...`. It sets `TMP`, `TEMP` and `CARGO_TARGET_DIR=D:/kelvin/target-shell`, builds with `-j 4`, and stops if the build fails. `SCALE=2` writes the 2x set.

The scenes are in `SCENES` in `shell/mod.rs`:

| Scene | Shows |
| --- | --- |
| `default` | Board view, every panel open, U5 selected, the agent at work. |
| `palette` | The palette on the query `usb`: nets and parts. |
| `palette-empty` | The palette before typing: suggested commands and the scope hints. |
| `palette-commands` | The palette on `>lay`: command scope only. |
| `proposal` | A pending agent proposal with its ghost tracks on the board. |
| `violation` | The clearance error selected, with measured and required values. |
| `collapsed` | The layers panel and the checks panel as pills. |
| `technical` | The technical layers expanded. |
| `kicad-colors`, `kicad-classic` | The two KiCad layer palettes. |
| `back-layer` | B.Cu active, so the back copper draws on top. |
| `schematic` | Schematic view of the root sheet. |
| `bare` | All panels hidden. |
| `kicad-keys` | The KiCad keymap preset, with the palette on `>zoom`. |
| `toast` | The toast after a proposal is accepted. |

Snapshots: `D:/kelvin/snaps/shell/<scene>-1x.png` and `<scene>-2x.png` for all 15 scenes.

Motion strips, from `--script` runs with the scripts in `D:/kelvin/snaps/shell/scripts/`:

| Strip | Checks |
| --- | --- |
| `glide-strip.png` | The layer-list hover highlight springs between rows. |
| `palette-glide-strip.png` | The palette highlight moves on the arrow keys. |
| `weight-strip.png` | A layer row gets heavier when it becomes active; no neighbour moves. |
| `switch-strip.png`, `toolswap-strip.png` | The view switch indicator glides; the tool icons crossfade in their cells. |
| `canvas-switch-strip.png` | The board fades out in 0.12 s and the sheet fades in. |
| `palette-open-strip.png` | The palette is complete in the first frame after mod+K. |
| `collapse-strip.png`, `collapse-right-strip.png` | A panel morphs into its pill; the column below springs up. |

The palette match has one unit test: `cargo test -p kelvin-app -j 4`.

## View-models for the engine wiring

All live in `shell/model.rs`. Coordinates are `V2` in board units (1 nm). The engine fills these; the shell only reads them.

| Struct | Fields | Engine source |
| --- | --- | --- |
| `Document` | `project`, `layers`, `active_layer`, `selection`, `violations`, `nets`, `components`, `agent`, `cursor`, `dirty` | One open board. |
| `LayerId` | `u8` | KiCad's `PCB_LAYER_ID`: F.Cu 0, B.Cu 2, In*n* is 2 + 2*n*. |
| `LayerRow` | `id`, `name`, `visible`, `opacity: u8` | The board layer table and the `.kicad_prl` visibility and opacity. |
| `Selection` | `kind`, `reference`, `value`, `groups: Vec<PropertyGroup>` | The selected item's properties, grouped as KiCad's property manager groups them. |
| `PropertyGroup`, `Property` | `title`, `props`; `name`, `value`, `editable` | |
| `PropValue` | `Text`, `Length(i32 nm)`, `Angle(i32 degrees)`, `Layer(LayerId)`, `Flag(bool)`, `Count(u32)` | |
| `Violation` | `id`, `severity`, `rule`, `message`, `items`, `measured`, `required`, `at`, `layer` | The engine's DRC result. `measured` and `required` are in nm. |
| `NetEntry` | `name`, `pads`, `class` | Board nets with pad counts and the net class. |
| `ComponentEntry` | `reference`, `value`, `footprint` | Footprints on the board. |
| `AgentStatus` | `session: Option<AgentSession>`, `proposal: Option<Proposal>` | The MCP session in `crates/cli`. |
| `AgentSession` | `name`, `activity`, `elapsed_s` | |
| `Proposal` | `title`, `author`, `summary`, `errors_before`, `errors_after`, `commands`, `nets` | A command batch the agent waits to commit. `commands` are the engine command lines. |
| `CursorStatus` | `pos`, `grid`, `units` | The canvas pointer and the project grid. |

Two placeholder pictures stand in for the engine renderer. They are not view-models:

- `shell/board.rs` draws the board from `placeholder/board.txt`. `placeholder/extract_board.py` writes that file from `RoyalBlue54L-Feather.kicad_pcb`, and `simplify.py` thins the zone outlines.
- `shell/sheet.rs` draws the root schematic from `placeholder/sheet.txt`. `placeholder/extract_sheet.py` writes that file from `RoyalBlue54L-Feather.kicad_sch`.

## Decisions

- **Dark only.** The brief asks for a cold look. A light theme doubles the visual checks, so it waits.
- **Three layer palettes.** "Kelvin" keeps every layer at equal OKLCH lightness, so no layer shouts. "KiCad" and "KiCad Classic" come from `builtin_color_themes.h`, so a KiCad user keeps their colour memory.
- **Inter and IBM Plex Mono.** Changing values use tabular figures (`ty::FIGURE`). Mono appears only on commands, file paths and the palette's scope prefixes.
- **Floating panels have a 0.5 px edge and two shadows.** A shadow alone does not show on the near-black ground. An edge alone disappears over bright copper.
- **Zones fill with a scanline fill.** KiCad's fractured zone polygons break Rune's ear clipping.
- **Copper weight.** Zones mix at 0.26 into the substrate. Inactive copper draws at 0.42, or 0.12 in high contrast. The active layer draws last, so it reads first.
- **The layer list shows the stackup as a cross-section.** The list order is the physical order, and the strip at its left makes that visible.
- **Keyboard commands land at once.** `on_key` and every path that opens or closes the palette call `tx.instant()`. Pointer actions keep their motion. A command used a hundred times a day must not wait for an animation.
- **Every root child of the shell has a key.** Without keys, a missing panel shifted the identities of its siblings, and the springs flew panels across the canvas.
- **A panel and its pill share one key.** The container springs between the two sizes, and the two faces crossfade inside its clip (`chrome::face`). Two surfaces never overlap.
- **Tooltips are Rune's `HelpLook`.** The delay is 0.2 s, the skip delay is 0.3 s, and the surface is inverted. They fade and scale; they do not slide.
- **The palette's fuzzy pass accepts a letter only at a word start or after the previous match.** Without that rule, `>lay` matched "Switch between Kelvin and KiCad keys".
- **Palette scope prefixes.** `>` commands, `#` nets, `@` parts, `!` checks.
- **The KiCad preset uses KiCad's real defaults.** It overrides four actions: zoom to fit (Home), zoom in (F1), zoom out (F2) and redo (mod+Y). The Kelvin keymap owns every other key.
- **Engine-only actions show a toast.** The toast says that the command runs once the engine is wired. Nothing pretends to work.
- **One toast list, not rune-kit's `ToastStack`.** The shell has one kind of toast.
- **The inspector hides in schematic view.** The mock has properties only for a footprint.
- **The schematic draws the real root sheet at 7 px/mm.** It shows the four sheets with their pins, the wires, buses, bus entry, junction and labels. At this zoom the page frame and title block are off screen, as in KiCad.

## Audits

The design-slop audit covered every 1x scene. It found and fixed these items:

- The accept toast repeated the proposal summary and broke it mid-phrase. It now states the title and the error change.
- The proposal truncated its command lines, so part of the change under review was hidden. The lines now wrap.
- The selected violation marker differed from the others only by size. It now has an accent ring.
- The schematic showed four empty boxes. It now draws the real root sheet.
- The palette matched letters scattered across words, and one group used two glyphs.

Measured contrast: muted ink is 6.9:1 on panels, 6.3:1 on the palette sheet, and 5.3:1 for the dimmed scope hints. The smallest text is 11 px (`ty::MICRO`). The agent halo pulses only while the agent works.

The code-deslop and ponytail passes removed `Property.editable` and `Violation.layer`, which nothing read. They also merged three nm-to-unit conversions into `model::length`.

## Remains

- Courtyards draw as bounding boxes, not as the real outlines.
- F.Fab is not drawn.
- The canvas does not pan to a selected violation. That work needs `Violation.layer` back, so that the jump can switch the active layer.
- Only U5 has mock properties.
- The schematic shows only the root sheet. It draws no placed symbols (mounting holes, logos), and a sheet cannot be entered.
- The status strip shows the board zoom in schematic view.
- There is no light theme.

## Machine notes

- Drive C has almost no free space. Builds set `TMP` and `TEMP` to `D:/kelvin/tmp`, or rustc crashes with `STATUS_STACK_BUFFER_OVERRUN`.
- Every cargo command uses `-j 4` and runs alone. Sibling streams compile at the same time, so a build of `kelvin-app` can take more than ten minutes.
- `kelvin-app --snap` can hang after a failed build left an old binary. `snap.sh` now stops on a failed build and caps each snap at 120 s.
