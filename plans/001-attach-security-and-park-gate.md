# Plan 001: Authenticate localhost attach port 47913, reject cross-protocol framing, and gate side effects in Mode::Park

> **Executor instructions**: Follow this plan step by step. Run every
> verification command and confirm the expected result before moving to the
> next step. If anything in the "STOP conditions" section occurs, stop and
> report — do not improvise. When done, update the status row for this plan
> in `plans/README.md` — unless a reviewer dispatched you and told you they
> maintain the index.
>
> **Drift check (run first)**:
> `git diff --stat 7a14361b8..HEAD -- crates/app/src/shell/attach.rs crates/app/src/shell/plugins/agent.rs crates/app/src/shell/plugins/ghost.rs crates/cli/src/session.rs crates/plugins/src/host.rs crates/plugins/src/run.rs`
> If any in-scope file changed since this plan was written, compare the
> "Current state" excerpts against the live code before proceeding; on a
> mismatch, treat it as a STOP condition.

## Status

- **Priority**: P0
- **Effort**: M
- **Risk**: MED
- **Depends on**: none
- **Category**: security
- **Planned at**: commit `7a14361b8`, 2026-12-05

## Why this matters

`kelvin-app` listens on `127.0.0.1:47913` with zero authentication and silently skips non-JSON lines (`let Ok(message) = serde_json::from_str::<Value>(&line) else { continue };`). Any malicious web page open in the user's browser can issue a CORS-safelisted `POST` (`Content-Type: text/plain`, `mode: "no-cors"`) whose HTTP request line and headers are skipped and whose JSON body executes arbitrary tool calls. Worse, attached `execute` runs QuickJS with `Permissions::all()`, and side-effecting host operations (`export_fab`, `export_ibom`, `export_model`, `panel_write`, `part_import`, `part_create`, `blender_open`) fire immediately during `Mode::Park` before the user ever approves the canvas proposal. Finally, `propose_parked` silently drops the reply channel if `inspect` returns `None`, causing raw transport disconnects.

## Current state

- `crates/app/src/shell/attach.rs` — TCP listener (`listen`, lines 173–184) and line reader (`serve`, lines 186–217); dispatches agent calls to `State`.
- `crates/cli/src/session.rs` — `attach()` client (lines 98–155) that connects to `127.0.0.1:<port>` and sends `{ "hello": name, "run": run }`.
- `crates/app/src/shell/agentbar/agents.rs` — spawns `claude` / `codex` / `droid` with `KELVIN_ATTACH_PORT` and `KELVIN_AGENT_RUN` passed to `kelvin mcp --attach`.
- `crates/app/src/shell/plugins/agent.rs` — `agent_execute` (lines 48–61) runs `Script::agent(args.code)` in `Mode::Park`.
- `crates/app/src/shell/plugins/ghost.rs` — `propose_parked` (lines 186–216) drops `reply` without sending an error when `seen` is `None`.
- `crates/plugins/src/run.rs` — `Script::agent` (lines 42–57) sets `permissions: Permissions::all()` and `Mode::{Apply, Preview, Park}`.
- `crates/plugins/src/host.rs` — host dispatch (lines 179–233) executes `export_fab`, `export_ibom`, `export_model`, `panel_write`, `part_import`, `part_create`, `blender_open` immediately without checking `Mode::Park`.

Current code excerpts:

```rust
// crates/app/src/shell/attach.rs:173-197
pub fn listen(port: u16, waker: Waker) -> std::io::Result<(u16, Receiver<Event>)> {
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    let port = listener.local_addr()?.port();
    let (send, events) = channel();
    std::thread::Builder::new().name("kelvin-attach".into()).spawn(move || {
        for (n, stream) in listener.incoming().flatten().enumerate() {
            let (send, waker) = (send.clone(), waker.clone());
            let _ = std::thread::Builder::new().name("kelvin-agent".into()).spawn(move || serve(n as u64 + 1, stream, &send, &waker));
        }
    })?;
    Ok((port, events))
}

fn serve(session: u64, stream: TcpStream, send: &Sender<Event>, waker: &Waker) {
    let Ok(mut writer) = stream.try_clone() else { return };
    let mut connected = false;
    for line in BufReader::new(stream).lines() {
        let Ok(line) = line else { break };
        let Ok(message) = serde_json::from_str::<Value>(&line) else { continue };
        if let Some(name) = message["hello"].as_str() {
```

```rust
// crates/app/src/shell/plugins/ghost.rs:186-192
pub(super) fn propose_parked(&mut self, mut parked: Parked, seen: Option<Seen>, label: String, author: Author, session: u64, reply: Option<Sender<Result<Value, String>>>, named: Option<Out>, report: Value) {
    let seen = match seen {
        Some(seen) => Some(seen),
        None => self.engine.as_mut().and_then(|engine| inspect(engine, &mut parked)),
    };
    let Some(Seen { board, on_board, lit, holding, summary, ghost }) = seen else { return };
```

Repo conventions to follow:
- **No comments** in Rust code (`AGENTS.md` + `xtask comments` merge gate fails on every comment outside `// Port of ` / `// Forced by `).
- Plain structs, typed errors (`AxError` / `Failure`), files under 1,000 lines, no new dependencies if stdlib/existing crates suffice (check `crates/engine/src/vcs/sha256.rs` or `getrandom`/`rand` already in `Cargo.lock`).
- Never print secrets in logs, errors, or tests.

## Commands you will need

| Purpose | Command | Expected on success |
| --- | --- | --- |
| Check CLI + plugins + app | `~/kelvin-build/lane-cargo <lane> check -p kelvin-plugins -p kelvin-cli -p kelvin-app` | exit 0, 0 errors |
| Comment gate | `~/kelvin-build/lane-cargo <lane> xtask comments` | exit 0, 0 violations |
| Plugins tests | `~/kelvin-build/lane-cargo <lane> test -p kelvin-plugins` | all pass |
| App attach/agentbar tests | `~/kelvin-build/lane-cargo <lane> test -p kelvin-app --bin kelvin-app attach` | all pass |

(On Windows PC via `~/kelvin-build/pc-sh <lane> '<cmd>'` for full builds/tests.)

## Scope

**In scope** (the only files you should modify):
- `crates/app/src/shell/attach.rs`
- `crates/app/src/shell/agentbar/agents.rs` (only to pass the attach token env var if needed)
- `crates/app/src/shell/plugins/agent.rs`
- `crates/app/src/shell/plugins/ghost.rs`
- `crates/cli/src/session.rs`
- `crates/plugins/src/host.rs`
- `crates/plugins/src/run.rs`
- `crates/plugins/src/session.rs` (only if `Mode` is plumbed into `Host` here)
- `crates/app/src/shell/attach_tests.rs` (or existing `#[cfg(test)]` module in `attach.rs`)

**Out of scope** (do NOT touch):
- `crates/engine/src/core/` (draft mechanics are Plan 002)
- `crates/app/src/shell/attach.rs:463-465` doc loading (Plan 009)
- `crates/plugins/src/policy.rs` capability table refactor (Plan 010)
- `crates/cli/src/mcp.rs` JSON-RPC layer

## Git workflow

- Branch: `lane/p001-attach-sec` from `v02`
- Plain commit messages per step (no co-author override, no comments in Rust code)
- Do NOT push or merge into `v02`

## Steps

### Step 1: Add per-launch attach token and strict line-1 handshake in `attach.rs` and `session.rs`

1. In `crates/app/src/shell/attach.rs`:
   - Generate a 256-bit random hex token once per listener launch (using `std::collections::hash_map::RandomState` is NOT cryptographic; read 32 bytes from OS entropy or reuse whatever CSPRNG / `Kiid::new_v4()` x 2 is already in `kelvin-engine` — verify whether `Kiid::new_v4()` uses `getrandom` first; if not, check `Cargo.lock` for `getrandom` / `rand`).
   - Write the token atomically with `0600` permissions (Unix `OpenOptionsExt::mode(0o600)`, Windows ACL or user-local settings dir) to `<user_settings_dir>/attach-<port>.token`, and delete it on listener drop / app exit. Also accept `KELVIN_ATTACH_TOKEN` env override for tests and Agent Bar child processes.
   - Expose the token on `Agents` so `crates/app/src/shell/agentbar/agents.rs` passes `KELVIN_ATTACH_TOKEN` (alongside `KELVIN_ATTACH_PORT` and `KELVIN_AGENT_RUN`) to the spawned MCP proxy.
   - Add a concurrent connection cap (`const MAX_CONNECTIONS: usize = 16;` via an `Arc<AtomicUsize>` counter decremented by an RAII guard on drop) and a per-line byte limit (`const MAX_LINE_BYTES: usize = 4 * 1024 * 1024;`) using `reader.take((MAX_LINE_BYTES + 1) as u64).read_line(&mut line)` instead of unbounded `.lines()`.
   - In `serve()`:
     - Require the **very first line** to parse as valid JSON containing `"hello": <str>` AND `"token": <str>` matching the listener's token in constant time (XOR fold over equal lengths).
     - On ANY parse error, oversized line, missing/wrong token, or HTTP verb prefix (`GET `, `POST `, `PUT `, `OPTIONS `, etc.), **immediately `break` and close the TCP stream** (never `continue` on malformed JSON).
     - Reject any subsequent line that fails JSON parsing or exceeds `MAX_LINE_BYTES` by closing the stream.
     - Set a short initial read timeout (e.g., 5 s) for the handshake line, then clear it after authentication so idle agents stay connected.
2. In `crates/cli/src/session.rs`:
   - In `attach()`, read the token from `KELVIN_ATTACH_TOKEN`, falling back to `<user_settings_dir>/attach-<port>.token` (same helper path).
   - Send `json!({ "hello": name, "run": run, "token": token })` as line 1.
   - If the token file is missing/unreadable, print an actionable error naming the expected app session and return exit code `1`.

**Verify**: `~/kelvin-build/lane-cargo <lane> check -p kelvin-cli -p kelvin-app` -> exit 0, 0 errors.

### Step 2: Block immediate external side effects while `Mode::Park` or `Mode::Preview` is active

1. Inspect `crates/plugins/src/host.rs` and `crates/plugins/src/session.rs` to confirm how `Mode` reaches `Host`.
2. Pass `mode: Mode` into `Host` (or `State` inside `host.rs`).
3. In `crates/plugins/src/host.rs` lines 179–233, guard every host operation that writes external files, hits the network, or launches external programs (`export_fab`, `export_ibom`, `export_model`, `panel_write`, `part_import`, `part_create`, `blender_open`):
   - When `mode == Mode::Preview`: refuse with `Failure::new("preview cannot perform side effects", op, "preview mode does not write files, fetch from the network, or launch programs", "run without preview: true to perform this action")`.
   - When `mode == Mode::Park`: refuse unless the operation is explicitly approved (i.e. attached `execute` running in `Mode::Park` cannot silently write arbitrary files, import over the network, or launch Blender before the user accepts a proposal). Return a structured `Failure` telling the caller to use the dedicated plugin/command approval path or ask the user to run the export/plugin directly.
   - Verify whether any built-in plugin tests in `crates/plugins` or `crates/app` call `export_fab`/`export_ibom`/`export_model`/`panel_write`/`part_import`/`part_create`/`blender_open` under `Mode::Park` (from the plugin panel `run_panel_plugin` in `crates/app/src/shell/plugins/run.rs:56`). **Important**: User-initiated plugin runs (`Origin::User`) DO run with `Mode::Park` in `run.rs:56`! Differentiate via `Author::Human` (user clicked Run in the plugin panel) vs `Author::Agent { .. }` (remote/attached agent) — OR add `allow_side_effects: bool` on `Script` (true for `Origin::User` and headless CLI `Mode::Apply`, false for attached `Origin::Agent` in `Mode::Park` and all `Mode::Preview`). Keep `Origin::User` flagship plugins (`Fab Bundle`, `Panelizer`, `Part Import`, `Open in Blender`) working seamlessly!

**Verify**: `~/kelvin-build/lane-cargo <lane> test -p kelvin-plugins` -> all pass.

### Step 3: Fix silent channel drop in `propose_parked`

1. In `crates/app/src/shell/plugins/ghost.rs:186-192`:
   ```rust
   let Some(Seen { board, on_board, lit, holding, summary, ghost }) = seen else {
       if let Some(reply) = reply {
           let error = AxError::new(
               Fault::Refused,
               Some(&label),
               "the proposal could not be inspected on the current design",
               "re-read the design with summary or check and retry",
           );
           let _ = reply.send(Err(named.map_or_else(|| error.cause.clone(), |out| out.error(&error))));
       }
       return;
   };
   ```

**Verify**: `~/kelvin-build/lane-cargo <lane> check -p kelvin-app` -> exit 0.

### Step 4: Add security regression tests

Write focused tests (in `crates/app/src/shell/attach.rs` `#[cfg(test)]` and `crates/plugins/src/host.rs` / `tests/`):
1. **Browser CSRF rejection test**: Connect raw `TcpStream` to `listen(0, ...)`, send `"POST / HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n{\"tool\":\"save\",\"args\":{}}\n"`. Assert the server closes the connection immediately and delivers **zero** `Event::Call` messages.
2. **Wrong/missing token rejection test**: Send `{"hello":"Agent","token":"wrong"}\n` and `{"tool":"summary","args":{}}\n` without hello. Assert connection closes and zero events arrive.
3. **Oversized line rejection test**: Send a line > `MAX_LINE_BYTES`. Assert connection closes without OOM.
4. **Valid handshake test**: Send `{"hello":"Agent","token":"<valid>"}\n` followed by a valid tool call. Assert `Event::Connected` and `Event::Call` arrive.
5. **Mode::Park agent side-effect gate test**: Run an agent `Script` (`allow_side_effects = false`) in `Mode::Park` calling `kelvin.export.fab(...)` / `kelvin.blender.open(...)`. Assert structured `Failure` and zero files written. Also assert `Origin::User` / `Mode::Apply` still succeeds.
6. **`propose_parked` stale/none inspect test**: Assert `reply` receives `Err(...)` instead of `RecvError`.

**Verify**:
- `~/kelvin-build/lane-cargo <lane> test -p kelvin-plugins` -> all pass
- `~/kelvin-build/lane-cargo <lane> test -p kelvin-app --bin kelvin-app attach` -> all pass
- `~/kelvin-build/lane-cargo <lane> xtask comments` -> exit 0

## Done criteria

- [ ] `~/kelvin-build/lane-cargo <lane> check -p kelvin-plugins -p kelvin-cli -p kelvin-app` exits 0
- [ ] `~/kelvin-build/lane-cargo <lane> xtask comments` exits 0
- [ ] All 6 new tests above exist and pass
- [ ] Existing `attach`, `agentbar`, and `plugin` tests pass with 0 regressions
- [ ] `git status` shows only in-scope files modified
- [ ] `plans/README.md` status row updated

## STOP conditions

Stop and report back (do not improvise) if:
- `Cargo.lock` has no CSPRNG crate (`getrandom` / `rand` / OS `/dev/urandom` / `BCryptGenRandom`) and adding one is needed (report which crate is already in `Cargo.lock` or ask before adding a new dependency).
- Any flagship plugin test fails because it expects `Origin::Agent` to execute `export_fab` / `panel_write` immediately without approval.
- Any verification command fails twice after a reasonable fix attempt.

## Maintenance notes

- Any new external tool connecting via `kelvin mcp --attach` must use `kelvin mcp --attach` (which reads the token file automatically) rather than raw TCP.
- Keep `allow_side_effects` explicit on `Script` whenever adding new host operations in `crates/plugins/src/host.rs`.
