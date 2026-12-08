<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/banner-dark.svg">
    <img alt="Kelvin" src=".github/assets/banner-light.svg" width="100%">
  </picture>
</p>

<h3 align="center">PCB design, reimagined.</h3>

<p align="center"><b>7x faster than KiCad 10 on KiCad's own boards. 138 of 138 measured jobs won.</b></p>

<p align="center">
  <a href="https://github.com/hridaya423/kelvin/releases"><img alt="Latest release" src="https://img.shields.io/github/v/release/hridaya423/kelvin?include_prereleases&style=flat-square&label=release&labelColor=1a1815&color=b05420"></a>
  <a href="LICENSE"><img alt="License: GPL-3.0-or-later" src="https://img.shields.io/badge/license-GPL--3.0--or--later-6b665f?style=flat-square&labelColor=1a1815"></a>
  <a href="docs/speed/scoreboard.md"><img alt="Median job: 7x faster than KiCad 10" src="https://img.shields.io/badge/median_job-7x_faster-b05420?style=flat-square&labelColor=1a1815"></a>
  <a href="https://github.com/sponsors/hridaya423"><img alt="Sponsor" src="https://img.shields.io/badge/sponsor-GitHub_Sponsors-6b665f?style=flat-square&labelColor=1a1815"></a>
</p>

<p align="center">
  <a href="https://github.com/hridaya423/kelvin/releases">Download</a> · <a href="#speed">Speed</a> · <a href="#agents">Agents</a> · <a href="docs/plans/2026-11-16-agent-native-eda.md">Architecture</a> · <a href="progress.md">Progress</a> · <a href="docs/deviations.md">Deviations from KiCad</a>
</p>

Kelvin is a PCB design tool in Rust for people and AI agents. It opens a KiCad 10 project and saves it in KiCad's format, so a design moves between the two programs. Everything around the files is new: one window, a GPU canvas, a command palette, and 650 tools that let an agent design the board with you.

<p align="center">
  <img alt="The intro film of Kelvin: the wordmark and a board are milled into a white ceramic slab, molten copper pours into them and cools, and the camera rises to the finished copper wordmark" src=".github/assets/intro.webp" width="100%">
</p>

<p align="center"><sub>The film that plays on the first run. Any key skips it.</sub></p>

- **Fast.** A whole job takes a median of 0.135 of KiCad's time and 0.22 of its peak memory. The design rule check of the Jetson AGX Thor baseboard takes 1.8 s; KiCad takes 48.8 s. [See the numbers](#speed).
- **One window.** Board, Schematic, Gerber, 3D, Footprint and Symbol are views of one window. KiCad gives each its own window.
- **Agent-native.** `kelvin mcp` serves 650 tools to Claude Code, Codex, Cursor or any MCP client. Each edit is a command, and undo reverts it. `kelvin mcp --attach` puts the agent on the board you have open, on local port 47913.
- **All of KiCad.** The push-and-shove router, zone fill, DRC and ERC, the SPICE simulator, the 3D viewer, the symbol and footprint editors, the Gerber viewer, jobsets, and the Plugin and Content Manager.
- **Your files stay KiCad files.** The engine is a file-by-file port of KiCad 10.0.8, with KiCad's rounding and order. [docs/deviations.md](docs/deviations.md) lists every place where Kelvin differs.
- **Brings your old designs.** Importers for Altium, Allegro, CADSTAR, Eagle, EasyEDA, EasyEDA Pro, Fabmaster, gEDA, LTspice, PADS and P-CAD.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/welcome-dark.png">
    <img alt="The first screen of Kelvin: the wordmark, New project, Open, Clone repository, and three recent projects drawn as finished boards" src="docs/images/welcome-light.png" width="100%">
  </picture>
</p>

| Board editor | Schematic editor, dark | Command palette |
| --- | --- | --- |
| [![The board editor with an 8-layer board and the layer list](docs/images/board.png)](docs/images/board.png) | [![The schematic editor in the dark look](docs/images/schematic.png)](docs/images/schematic.png) | [![The command palette with the parts that match r1](docs/images/palette.png)](docs/images/palette.png) |

## Speed

On KiCad's own demo boards, Kelvin finished each of 138 measured jobs faster than KiCad 10.0.8. A whole job (start, load, work, write) took a median of 0.135 of KiCad's time, which is 7 times faster. The slowest job still took 0.59 of KiCad's time.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/speed-dark.svg">
    <img alt="Bar chart of six jobs on the Jetson AGX Thor baseboard. Design rule check: 27 times faster than KiCad, 48.8 s to 1.83 s. Load the board: 19 times, 7.14 s to 0.38 s. Gerber export: 12 times, 14.3 s to 1.20 s. Design rule check with zone refill: 11 times, 90.8 s to 8.07 s. Electrical rule check: 6 times, 3.38 s to 0.52 s. Zone fill: 4 times, 15.7 s to 4.15 s." src=".github/assets/speed-light.svg" width="100%">
  </picture>
</p>

The test: Kelvin's `perf` build against `kicad-cli` 10.0.8 on an Intel Core i9-13900K with Windows, one timed run for each job after a warm-up, on 2026-11-30. "Load the board" and "Zone fill" are timers inside each program; the other four rows are whole processes. [docs/speed/scoreboard.md](docs/speed/scoreboard.md) has all 138 rows and the command that produced them.

The canvas is a wgpu renderer. A replay of pan and zoom on a Mac mini M4 at 2880 x 1800 cost 2.8 ms of CPU for the median frame. GPU time is not measured yet.

## Install

### Windows

1. Download `Kelvin-windows-x64.exe` from the [latest release](https://github.com/hridaya423/kelvin/releases).
2. Run it and choose a folder. It unpacks a `Kelvin` folder of 354 MB.
3. Run `Start Kelvin.cmd` in that folder.

> [!NOTE]
> Kelvin is a beta because it is early, and much is still to improve. Keep a copy of any design that matters, as with any new tool.

> [!NOTE]
> The file is not code signed. If Windows SmartScreen stops it, choose **More info**, then **Run anyway**.

The package holds KiCad 10's symbol and footprint libraries. It holds no 3D models.

### macOS

1. Download `Kelvin-macos-arm64.dmg` from the [latest release](https://github.com/hridaya423/kelvin/releases). It needs a Mac with Apple silicon.
2. Open it and drag Kelvin to Applications.
3. The app is not notarized, so macOS refuses its first start. Run this command once, then open Kelvin:

```sh
xattr -dr com.apple.quarantine /Applications/Kelvin.app
```

### Linux

Download `Kelvin-linux-x86_64.tar.xz` from the [latest release](https://github.com/hridaya423/kelvin/releases). It needs x86_64 and glibc 2.35 or later.

```sh
tar -xf Kelvin-linux-x86_64.tar.xz
./Kelvin/kelvin.sh
```

The package holds no ngspice. The simulator needs `libngspice` from your system.

## Build

Kelvin uses Rust edition 2024. The repository refuses a cargo command that has no build directory, so set `CARGO_TARGET_DIR` first.

```sh
export CARGO_TARGET_DIR="$HOME/kelvin-build/target"
cargo build --bin kelvin-app
"$CARGO_TARGET_DIR/debug/kelvin-app" path/to/project.kicad_pro
```

A build from the source reads the stock symbol and footprint libraries of a KiCad 10 installation. Set `KICAD_STOCK_DATA_HOME` to the `share/kicad` folder of that installation.

On its first run, Kelvin plays a short film and then asks whether to bring in your KiCad settings. Kelvin keeps its settings in its own folder and leaves the folder of KiCad as it is.

## Agents

The `kelvin` program is the server. An install does not put it on your `PATH`, so let it register itself with your client:

```sh
/Applications/Kelvin.app/Contents/MacOS/kelvin ax setup --install claude-code
```

`--install` takes `claude-code`, `codex`, `cursor` or `droid`. On Windows the program is `Kelvin\bin\kelvin.exe` and on Linux `Kelvin/bin/kelvin`, inside the folder you unpacked.

For any other MCP client, give the full path:

```json
{
  "mcpServers": {
    "kelvin": { "command": "/full/path/to/kelvin", "args": ["mcp"] }
  }
}
```

`kelvin mcp` works on project files. `kelvin mcp --attach` works on the design that the running app has open.

The 650 tools open and save a design, apply edits in batches, run the checks, and render pictures. An agent sees its own work: `render` returns a picture of the board. `kelvin` also accepts the command line of `kicad-cli`: `fp`, `jobset`, `pcb`, `sch`, `sym` and `version`.

## Pictures without a window

The app draws a named scene to a PNG file and opens no window. Use this to review an interface change.

```sh
"$CARGO_TARGET_DIR/debug/kelvin-app" --scene default --size 1440x900 --scale 2 --at 1 \
  --snap board.png path/to/project.kicad_pro
```

`--script FILE.json` replays timed input, and `--strip` tiles the frames of a transition into one image.

## Layout

| Path | Contents |
| --- | --- |
| `crates/engine` | S-expression layer, design model, geometry, fonts, project files, commands, checks |
| `crates/render` | wgpu scene, pipelines, camera, PNG output |
| `crates/app` | the application: Rune shell, canvas host, panels, theme |
| `crates/cli` | the `kelvin` binary: KiCad's command line and the MCP server |
| `xtask` | corpus harness, KiCad oracle, package builder |
| `vendor/rune` | the Rune interface library at the pinned revision |

## Tests

```sh
cargo test -p kelvin-app --bin kelvin-app
cargo test -p kelvin-render --lib
cargo xtask comments
```

The round-trip and oracle gates compare Kelvin's output with `kicad-cli` on KiCad's own demo and test files. [AGENTS.md](AGENTS.md) describes the gates and the rules for a port.

## Status

Kelvin is a working name, and the work is in progress. [progress.md](progress.md) states what works. KiCad® is a registered trademark of LF Projects, LLC. Kelvin is an independent project and is not affiliated with or endorsed by the KiCad project or LF Projects.

## Sponsor

Kelvin is free software, and one person maintains it. [Sponsor the work on GitHub](https://github.com/sponsors/hridaya423).

## License

GPL-3.0-or-later, the licence of KiCad. See [LICENSE](LICENSE).
