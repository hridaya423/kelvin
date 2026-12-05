# Plan 003: Fix Blender Python injection, HTTP client security defects, Python plugin trust bypass, and 25 ms watcher polling

> **Executor instructions**: Follow this plan step by step. Run every
> verification command and confirm the expected result before moving to the
> next step. If anything in the "STOP conditions" section occurs, stop and
> report — do not improvise. When done, update the status row for this plan
> in `plans/README.md` — unless a reviewer dispatched you and told you they
> maintain the index.
>
> **Drift check (run first)**:
> `git diff --stat 7a14361b8..HEAD -- crates/plugins/src/export/blender.rs crates/plugins/src/export/blender_rig.py crates/engine/src/http_lib/transport.rs crates/engine/src/parts/fetch.rs crates/plugins/src/trust.rs crates/plugins/src/python.rs crates/app/src/shell/plugins/watch.rs`
> If any in-scope file changed since this plan was written, compare the
> "Current state" excerpts against the live code before proceeding; on a
> mismatch, treat it as a STOP condition.

## Status

- **Priority**: P0
- **Effort**: M
- **Risk**: LOW
- **Depends on**: none
- **Category**: security
- **Planned at**: commit `7a14361b8`, 2026-12-05

## Why this matters

Four independent security and resource-waste defects exist in v0.2's external I/O boundaries:
1. `blender.rs:96` templates JSON into a Python **raw** triple-quoted string (`r"""__CONFIG__"""`), where `\"\"\"` does NOT escape quotes — allowing Python code injection from any model path containing `"""` or ending with `\`.
2. `http_lib/transport.rs:299-358` resends `Authorization: Token <token>` across cross-origin redirects and HTTPS-to-HTTP downgrades, allows CRLF header injection, allocates unbounded memory (`limit = u64::MAX` for `parts/fetch.rs` and uncapped `read_line()` for HTTP headers), and leaks detached connect threads on cancel.
3. `plugins/trust.rs:34-59,90` skips dotfiles, stops hashing at `depth < 3`, hashes unreadable files as empty, and leaves warm Python workers running without hash re-verification.
4. `app/src/shell/plugins/watch.rs:9` wakes 40 times per second (`EVERY = 25 ms`) forever to recursively `read_dir` + `stat` all plugin folders.

## Current state

- `crates/plugins/src/export/blender.rs:82-97` + `crates/plugins/src/export/blender_rig.py:9` — embeds `CONFIG = json.loads(r"""__CONFIG__""")`.
- `crates/engine/src/http_lib/transport.rs:69-98,152-184,240-246,299-358` — hand-rolled HTTP/1.1 client.
- `crates/engine/src/parts/fetch.rs:50-53,117-122` — uses `transport::get_bytes` / `post_bytes` with unbounded limit and `/tmp/kelvin-parts-cache` fallback.
- `crates/plugins/src/trust.rs:34-105` + `crates/plugins/src/python.rs:217-222` — project Python plugin content hashing and warm worker map.
- `crates/app/src/shell/plugins/watch.rs:9,37-48` — 25 ms sleep loop.

Current excerpts:

```rust
// crates/plugins/src/export/blender.rs:96
RIG.replace("__CONFIG__", &config.to_string().replace("\"\"\"", "\\\"\\\"\\\""))
```

```python
# crates/plugins/src/export/blender_rig.py:9
CONFIG = json.loads(r"""__CONFIG__""")
```

```rust
// crates/engine/src/http_lib/transport.rs:341-358
fn request(url: &str, request_headers: &[(String, String)], mut post: Option<&[u8]>, follow_redirects: bool, progress: Progress) -> Result<(u16, Vec<(String, String)>, Vec<u8>), String> {
    let mut current = url.to_string();
    for _ in 0..=MAX_REDIRECTS {
        let parsed = Url::parse(&current)?;
        let (status, headers, body) = fetch(&parsed, request_headers, post, u64::MAX, None, progress)?;
        if follow_redirects && matches!(status, 301 | 302 | 303 | 307 | 308) {
            if let Some((_, location)) = headers.iter().find(|(name, _)| name == "location") {
                current = parsed.resolve(location);
                if matches!(status, 301 | 302 | 303) {
                    post = None;
                }
                continue;
            }
        }
        return Ok((status, headers, body));
    }
    Err("Maximum (30) redirects followed".to_string())
}
```

```rust
// crates/plugins/src/trust.rs:34-51
fn files(dir: &Path, prefix: &str, depth: u32, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name == "__pycache__" {
            continue;
        }
        let path = entry.path();
        let relative = format!("{prefix}{name}");
        if path.is_dir() {
            if depth < 3 {
                files(&path, &format!("{relative}/"), depth + 1, out);
            }
        } else {
            out.push((relative, path));
        }
    }
}
```

Repo conventions:
- **No comments** in Rust code (`xtask comments` must pass).
- `KELVIN_OFFLINE=1` must stay enforced in all tests (use localhost/mock streams or unit tests, never real external URLs).

## Commands you will need

| Purpose | Command | Expected on success |
| --- | --- | --- |
| Check affected crates | `~/kelvin-build/lane-cargo <lane> check -p kelvin-engine -p kelvin-plugins -p kelvin-app` | exit 0 |
| HTTP & parts tests | `~/kelvin-build/lane-cargo <lane> test -p kelvin-engine http_lib parts` | all pass |
| Plugins trust/blender tests | `~/kelvin-build/lane-cargo <lane> test -p kelvin-plugins` | all pass |
| Comment gate | `~/kelvin-build/lane-cargo <lane> xtask comments` | exit 0 |

## Scope

**In scope**:
- `crates/plugins/src/export/blender.rs`
- `crates/plugins/src/export/blender_rig.py`
- `crates/engine/src/http_lib/transport.rs`
- `crates/engine/src/parts/fetch.rs`
- `crates/plugins/src/trust.rs`
- `crates/plugins/src/python.rs`
- `crates/app/src/shell/plugins/watch.rs`

**Out of scope**:
- `crates/plugins/src/sandbox.rs` (Plan 007)
- `crates/app/src/shell/attach.rs` (Plan 001)
- Adding new third-party HTTP crates (`reqwest` etc.) — fix `transport.rs` in place

## Git workflow

- Branch: `lane/p003-io-hardening` from `v02`
- Do NOT push or merge into `v02`

## Steps

### Step 1: Fix Blender rig config injection

1. In `crates/plugins/src/export/blender_rig.py`:
   - Import `base64` and replace line 9 with:
     ```python
     CONFIG = json.loads(base64.b64decode("__CONFIG_B64__").decode("utf-8"))
     ```
2. In `crates/plugins/src/export/blender.rs:82-97`:
   - Base64-encode `config.to_string().as_bytes()` (use a 15-line pure-Rust standard base64 helper or reuse `kelvin_engine`'s existing base64 encoder if present — check with `rg "fn encode" crates/engine/src/`).
   - Substitute `"__CONFIG_B64__"` with the base64 ASCII string (guaranteed `[A-Za-z0-9+/=]`, impossible to break out of double quotes).
3. Add a unit test in `blender.rs` passing a model path containing `"""`, `\`, `'`, and `\n` and asserting the generated script parses cleanly in Python (`python3 -c` or structural check that `__CONFIG_B64__` contains only base64 chars and decodes back to the exact path).

**Verify**: `~/kelvin-build/lane-cargo <lane> test -p kelvin-plugins blender` -> all pass.

### Step 2: Harden `http_lib/transport.rs` and `parts/fetch.rs`

1. In `crates/engine/src/http_lib/transport.rs`:
   - **CRLF / control-char validation**: In `Url::parse` and `fetch`, reject any `\r`, `\n`, or `\0` in `url.host`, `url.target`, and every `(name, value)` in `request_headers` with `Err("invalid control character in HTTP request".to_string())`.
   - **Strip sensitive headers on origin change**: In `request()`, record `initial_origin = (parsed.https, parsed.host.to_ascii_lowercase(), parsed.port)`. On any redirect where `(next.https, next.host.to_ascii_lowercase(), next.port) != initial_origin` (including `https -> http` downgrade), strip headers whose lowercased name is `"authorization"`, `"proxy-authorization"`, or `"cookie"` for all subsequent hops.
   - **Bound header reads and response bodies**:
     - Define `const MAX_HEADER_LINE: usize = 16 * 1024;`, `const MAX_HEADERS: usize = 128;`, `const DEFAULT_BODY_LIMIT: u64 = 64 * 1024 * 1024;` (64 MiB).
     - Enforce `MAX_HEADER_LINE` inside `read_line()` and `MAX_HEADERS` in the header loop, returning `Err` instead of looping without bound.
     - Replace `u64::MAX` at `transport.rs:345` with `DEFAULT_BODY_LIMIT` (add a `limit` parameter if any caller legitimately needs more).
   - **Fix `parts/fetch.rs:50-53`**: Never fall back to world-shared `/tmp/kelvin-parts-cache`; include a per-user/per-process suffix or create a `0700` dir on Unix.
2. Add unit tests in `crates/engine/src/http_lib/transport.rs`:
   - Rejects CRLF in URL path/host and header values.
   - Strips `Authorization` on cross-host redirect and `https -> http` redirect (spin up two ephemeral `127.0.0.1:0` mock `TcpListener`s).
   - Rejects response header lines > `MAX_HEADER_LINE` and bodies > `limit`.

**Verify**: `~/kelvin-build/lane-cargo <lane> test -p kelvin-engine http_lib parts` -> all pass.

### Step 3: Close Python plugin trust-hash bypass and invalidate stale warm workers

1. In `crates/plugins/src/trust.rs`:
   - Remove the `depth < 3` cap in `files()`. Instead, track visited canonical directory paths in a `HashSet<PathBuf>` to stop symlink cycles, enforce a total file count cap (e.g. `4_096` files) and total hashed byte cap (e.g. `64 MiB`), and **fail closed (`Result<String, Failure>`)** if any file or directory cannot be read or if any symlink resolves outside the plugin's canonical root directory.
   - Include hidden files/directories (except `.git`) in the hash; reject any `.pyc` / `__pycache__` files or pass `PYTHONDONTWRITEBYTECODE=1` to the Python worker in `crates/plugins/src/python.rs`.
   - Change `content_hash` to return `Result<String, Failure>` and propagate errors in `trust_in` and `check_in` (remove `.unwrap_or_default()` at line 59).
2. In `crates/plugins/src/python.rs`:
   - Set `.env("PYTHONDONTWRITEBYTECODE", "1")` on the spawned Python worker command.
   - Record `(plugin_dir, content_hash)` alongside each warm worker in `Python::workers`. Before dispatching a request to an existing warm worker for a non-`BuiltIn` plugin, re-run `trust::check(plugin)` and compare the live hash; if it changed, kill and drop the worker before returning the trust error or respawning.
3. Add unit tests in `crates/plugins/src/trust.rs`:
   - File modified at directory depth 5 invalidates trust.
   - Hidden `.helper.py` added/modified invalidates trust.
   - Symlink pointing outside the plugin directory is rejected.

**Verify**: `~/kelvin-build/lane-cargo <lane> test -p kelvin-plugins trust python` -> all pass.

### Step 4: Replace 25 ms busy-polling in `plugins/watch.rs`

1. Check `crates/app/src/shell/plugins/watch.rs` and its callers (grep `Watch::start` across `crates/app/src`).
2. Increase idle poll interval `EVERY` from `Duration::from_millis(25)` to `Duration::from_millis(500)` (a 20x reduction in idle disk wakeups), AND add an explicit `Watch::wake(&self)` (via a `Condvar` + `Mutex<bool>` instead of `std::thread::sleep`) so:
   - `Drop` wakes the watcher immediately instead of sleeping up to 500 ms on shutdown.
   - Window focus gain or manual `plugin reload` can trigger an immediate refresh in <5 ms without constant 40 Hz disk polling.
   - Note: check `v02-plugins.md` or tests for any hot-reload timing assertion (e.g. `<50 ms` test); if a test asserts fast reload, have the test call `watch.wake()` or verify what timing the test uses before committing!

**Verify**:
- `~/kelvin-build/lane-cargo <lane> test -p kelvin-app --bin kelvin-app plugin` -> all pass
- `~/kelvin-build/lane-cargo <lane> xtask comments` -> exit 0

## Done criteria

- [ ] `~/kelvin-build/lane-cargo <lane> check -p kelvin-engine -p kelvin-plugins -p kelvin-app` exits 0
- [ ] `~/kelvin-build/lane-cargo <lane> xtask comments` exits 0
- [ ] All new tests for Blender injection, HTTP CRLF/redirect/limit, Python trust depth/hidden/symlink, and plugin watch pass
- [ ] `git status` shows only in-scope files modified
- [ ] `plans/README.md` status row updated

## STOP conditions

Stop and report back if:
- Any `http_lib` test depends on forwarding `Authorization` across different hosts (check `crates/engine/src/http_lib/` tests first).
- Any plugin hot-reload test fails with `EVERY = 500 ms` and does not have a focus/wake hook (report the failing test name; do not weaken the test silently).
- Verification fails twice after reasonable fixes.

## Maintenance notes

- `transport.rs::get_from_one_host` (used by `model3d/stock.rs`) already enforces same-origin redirects and explicit size limits; keep it stricter than `request()`.
- If `notify` is ever added to the workspace later, `Watch` can swap its `Condvar::wait_timeout` loop for OS FSEvents/ReadDirectoryChangesW cleanly behind the same struct API.
