<p align="center"><img src="assets/icon.svg" width="96" height="96" alt="Kelvin"></p>

<h1 align="center">Kelvin</h1>

<p align="center">A PCB design tool in Rust: a port of KiCad 10 that people and agents drive through one command core.</p>

<p align="center">
  <a href="docs/plans/2026-11-16-agent-native-eda.md">Architecture</a> · <a href="progress.md">Progress</a> · <a href="docs/deviations.md">Deviations from KiCad</a> · <a href="docs/design-bar.md">Design bar</a>
</p>

Kelvin is a working name. The project ports KiCad 10.0.8 to Rust file by file and keeps KiCad's behaviour, file formats and names. It adds a command core that an agent can call, a wgpu renderer and an interface built on Rune. The work is in progress: [progress.md](progress.md) states what works.

![The board editor with the pic_programmer demo board of KiCad](docs/images/board.png)

## Build

Kelvin uses Rust edition 2024. The repository refuses a cargo command that has no build directory, so set `CARGO_TARGET_DIR` first.

```sh
export CARGO_TARGET_DIR="$HOME/kelvin-build/target"
cargo build --bin kelvin-app
"$CARGO_TARGET_DIR/debug/kelvin-app" path/to/project.kicad_pro
```

Kelvin opens KiCad projects. It reads the stock symbol and footprint libraries of a KiCad 10 installation: set `KICAD_STOCK_DATA_HOME` to that installation's `share/kicad` folder.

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
| `crates/cli` | the `kelvin` binary: KiCad's command line and an MCP server |
| `xtask` | corpus harness, KiCad oracle, package builder |
| `vendor/rune` | the Rune interface library at the pinned revision |

## Tests

```sh
cargo test -p kelvin-app --bin kelvin-app
cargo test -p kelvin-render --lib
cargo xtask comments
```

The round-trip and oracle gates compare Kelvin's output with `kicad-cli` on KiCad's own demo and test files. [AGENTS.md](AGENTS.md) describes the gates and the rules for a port.

## License

GPL-3.0-or-later, the licence of KiCad. See [LICENSE](LICENSE).
