# Agent marks

The setup step "Connect your agents" draws the mark of each program next to its name. The marks are in `crates/app/src/start_wizard/marks.rs`, inside the binary. Kelvin draws each one in one colour (the text colour of the theme) and loads nothing from the network.

| Program | Source |
| --- | --- |
| Claude Code | `@lobehub/icons-static-svg` 1.107.0, `icons/claudecode.svg` |
| Codex | `@lobehub/icons-static-svg` 1.107.0, `icons/codex.svg` |
| Droid | Factory's site icon, `https://factory.com/favicon.svg`, read on 2026-12-08; the background square is left out |
| Cursor | `@lobehub/icons-static-svg` 1.107.0, `icons/cursor.svg` |
| Claude Desktop | `@lobehub/icons-static-svg` 1.107.0, `icons/claude.svg` |
| VS Code | no mark: a plain code glyph drawn for Kelvin (simple-icons removed Microsoft's marks at Microsoft's request) |
| Windsurf | `@lobehub/icons-static-svg` 1.107.0, `icons/windsurf.svg` |
| Gemini CLI | `@lobehub/icons-static-svg` 1.107.0, `icons/geminicli.svg` |
| Zed | `simple-icons` 16.40.0, `icons/zedindustries.svg` |

## Trademarks

Each name and mark belongs to its owner (Anthropic, OpenAI, Factory, Anysphere, Microsoft, Codeium, Google, Zed Industries). Kelvin uses a mark only to say which program it connects to (nominative use). No owner sponsors or endorses Kelvin.

## Licences of the vector files

`simple-icons` is CC0-1.0. `@lobehub/icons-static-svg` is MIT:

```
MIT License

Copyright (c) 2023 LobeHub

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
