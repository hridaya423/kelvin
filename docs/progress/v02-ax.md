# v0.2 lane `ax`: AX facade, MCP v2, `kelvin ax`

Scope: `docs/briefs/v02-lanes.md` section "ax" (spec `docs/plans/2026-12-03-kelvin-v02-design.md` 1.1 to 1.4).
Branch `lane/ax`, worktree `/Users/hridyaagrawal/Honey/kelvin-wt/ax`, build dir `~/kelvin-build/target-ax`.

## Measuring

- Script: `tools/ax/mcp_session.py --kelvin BIN --calls FILE.json [--flag ARG]... [--show]` speaks JSON-RPC to `kelvin mcp` over stdio, lists the tools, then runs each call of the file.
  It prints per reply: `wire` (the whole JSON-RPC line), `text` (the bytes of the `content` text blocks), `structured` (the bytes of `structuredContent`), image sizes, and the time.
- Tokens: bytes / 4 for text. An image costs width x height / 750 tokens (Anthropic's vision formula).
- Boards: copies of `~/kelvin-ref/kicad/demos/pic_programmer` and `.../jetson-agx-thor-baseboard` in `~/kelvin-build/tmp-ax/boards`.
- Builds are debug builds (the lane rule); every time below is a debug-build time on this MacBook.

## Baseline (before any change, commit aa75078, binary copied to `~/kelvin-build/tmp-ax/kelvin-baseline`)

`tools/list`: 650 tools, 637,111 bytes, ~159,277 tokens.

The five reads with the old surface (the calls files are `~/kelvin-build/tmp-ax/base-{pic,jetson}.json`; "parts near U1" takes two calls today: `components` to find U1, then `items` with a box of +-10 mm in nanometres):

pic_programmer:

```
1 summary                    summary          wire      2139 B  text       951 B ~    237 tok  structured       951 B        0.5 ms
2a parts near U1: locate     components       wire    108821 B  text     51239 B ~  12809 tok  structured     51247 B        9.2 ms
2b parts near U1: box        items            wire       501 B  text       182 B ~     45 tok  structured       182 B        2.2 ms
3 one net                    board_net_items  wire      5465 B  text      2514 B ~    628 tok  structured      2514 B       29.9 ms
4 drc                        drc_markers      wire     40045 B  text     19294 B ~   4823 tok  structured     19306 B      729.0 ms
5 render near U1             render           wire    172211 B  text        66 B ~     16 tok  structured        66 B  1600x1600 png ~3413 tok    845.3 ms
total (with open)                             wire    331321 B  text     75197 B ~  18799 tok  images ~3413 tok
```

jetson-agx-thor-baseboard (open: 7.6 s):

```
1 summary                    summary          wire     13247 B  text      6167 B ~   1541 tok  structured      6167 B       12.9 ms
2a parts near U1: locate     components       wire   2058473 B  text    980039 B ~ 245009 tok  structured    980039 B      212.9 ms
2b parts near U1: box        items            wire      8465 B  text      3916 B ~    979 tok  structured      3916 B      219.5 ms
3 one net                    board_net_items  wire      5359 B  text      2465 B ~    616 tok  structured      2465 B        9.2 ms
4 drc                        drc_markers      wire    482007 B  text    233035 B ~  58258 tok  structured    233050 B    59418.7 ms
5 render near U1             render           wire    896737 B  text        67 B ~     16 tok  structured        67 B  1600x1600 png ~3413 tok  21477.9 ms
total (with open)                             wire   3477535 B  text   1231856 B ~ 307964 tok  images ~3413 tok
```

Observations:
- Every JSON result goes out twice (`content` text and `structuredContent`): the wire is about twice the data.
- `components` on jetson is 980 KB (~245k tokens), ten times Claude Code's 25,000-token default limit for one MCP result; an agent cannot find U1 by its name without it.
- DRC on jetson returns 233 KB and takes 59 s; render takes 21.5 s cold (a new GPU device, a board clone, a connectivity rebuild and a scene build on each call).

## Sources and what I took from each

- MCP specification 2025-06-18, server/tools: `structuredContent` is optional; "For backwards compatibility, a tool that returns structured content SHOULD also return the serialized JSON in a TextContent block." `outputSchema` is optional; when present the server MUST conform. Tool execution errors are results with `isError: true`; unknown tools and malformed requests are JSON-RPC errors. Image content is `{type: image, data: base64, mimeType}`.
- Claude Code's MCP client (docs `code.claude.com/docs/en/mcp`, issues anthropics/claude-code #79944, #111999, #86032): when a result has both, the model receives `JSON.stringify(structuredContent)` and the text blocks are dropped; image blocks survive. Default `MAX_MCP_OUTPUT_TOKENS` 25,000; text over 50,000 characters goes to a file. `outputSchema` is not shown to the model (#90150).
- TOON v4.4 (github.com/toon-format/spec SPEC.md): objects as `key: value` with 2-space nesting; primitive arrays inline `key[N]: a,b`; uniform object arrays as `key[N]{a,b}:` with one row per item; list form `- ` otherwise; `key: []` for empty; quoting rules of 7.2 (empty, leading or trailing space, true/false/null, numeric-like, `:` `"` `\` brackets braces, control characters, the delimiter, a leading `-` or `#`); keys bare only when they match `^[A-Za-z_][A-Za-z0-9_.]*$`; numbers without exponent between 1e-6 and 1e21, `-0` is `0`, NaN and infinities are `null`.
- axi.md (AXI): 3-4 fields per row by default with a `fields` option; totals with every list (`showing 20 of 412`); explicit empty states (`0 matches`); `next` hints as complete commands with placeholders; truncation names its size and the way to get more; errors in the same format with a `help` line that names the fixing command; exit 0 success, 1 error, 2 usage; unknown flags rejected; a SKILL.md generated from the home view, description written as a trigger.
- Anthropic, "Writing effective tools for agents": few tools that target workflows; semantic names instead of UUIDs (a concise mode cut a Slack result from 206 to 72 tokens); pagination, filtering and truncation with steering text; Claude Code's 25,000-token limit; errors that say what to change; descriptions written for a new hire.
- Anthropic, "Code execution with MCP": a `search_tools` step with detail levels (name, description, full schema) instead of loading every schema; keep intermediate data out of the context (150,000 to 2,000 tokens in their workflow).
- Cloudflare, "Code Mode": two tools, `search` (runs over the API spec, returns only the matching pieces) and `execute`; the surface stays about 1,000 tokens however large the API.

## Decisions

## Done

## In work

## Remaining
