# Changes to Rune in this copy

This folder holds the crate `rune` of the Rune project at revision `eb5ae6c9f77b1a0051d8e1e5ee936ebea086bb90`
(`crates/rune` of `https://github.com/anomalyco/rune`), with the file `LICENSE` of that revision (MIT).
The root `Cargo.toml` of Kelvin points Cargo at it with `[patch."https://github.com/anomalyco/rune"]`.
Every other Rune crate still comes from the pinned revision. Nothing goes to the Rune project.

## Changes to the copy itself

- `Cargo.toml`: `edition` and `license` are written out instead of inherited from the Rune workspace. The `[lints]`,
  `[dev-dependencies]`, `[[example]]` and `[[test]]` sections are removed. The path dependencies on `rune-motion`,
  `rune-staging`, `rune-taffy`, `procwatch` and `tiny-skia-path` are git dependencies at the pinned revision, so that
  Cargo uses one copy of each crate.
- The folders `tests`, `examples` and `artifacts` and the file `README.md` are not copied. The tests of this crate do not
  build here, because the dev dependencies are removed.
- Text files have LF line endings (`.gitattributes` of Kelvin).

## Changes to the source

| File | Change | Reason |
| --- | --- | --- |
| `src/input/canvas_input.rs` | `PointerButton::Secondary` has a bit (16) in `El::pointer_buttons`. | A canvas takes a drag with the secondary button (Mouse settings: right button drag). |
| `src/runtime/input/gesture.rs` | `Runtime::hold_button`: the second half of `button_down`, as a method. | `secondary_down` starts the same held press. |
| `src/runtime/input/secondary.rs` | `secondary_down` holds a press for an element that opted in to `Secondary` and has `on_drag`; `secondary_up` releases it, and `on_secondary_press` fires only when the press did not move. | KiCad opens the context menu on the release of a right click that did not drag, and pans or zooms when it did. |
| `src/el/text.rs` | `El::no_wrap`: a multi-line text field keeps its lines whole. | The line number gutter of the Setup rules editor lines up with the lines. |
| `src/el/tx.rs`, `src/runtime/frame.rs`, `src/runtime/input/action.rs`, `src/runtime/input/titlebar.rs`, `src/window/lifecycle.rs` | `Tx::warp_pointer(point)`: the host moves the OS pointer to the window point with `Window::set_cursor_position` after the handler. | Mouse settings: Center and warp cursor on zoom, and the cursor keys, move the pointer as KiCad's `WarpMouse` does. |
| `src/render/occlusion.rs`, `src/render.rs`, `src/render/upload.rs`, `src/render/layers.rs`, `src/render/pipelines.rs` | `prepare` finds the large instances of the window's pass (outside layer scopes) that later opaque ones cover: a rectangle with an opaque fill and no border or fade (inside its corners and clip, with a margin of 1.5 pixels), or an effect slot that the compositor declares opaque with `Renderer::set_opaque_effects`. The pass leaves out each covered instance, and draws a partly covered one inside a scissor on the part that shows. Off with springs, backdrop reads and native surfaces. The shader and the uploaded instances do not change. With `Renderer::keep_opaque_regions(true)`, the inside of each large opaque rectangle (at most 4) that only plain instances and whole layer scopes without images reach after it is kept in a texture of the renderer: it is drawn there inside a scissor only when one of those instances, the glyph atlas, the viewport or the blend flags changed, and `draw_with` copies it into the target after the pass (a target without `COPY_DST` gets the instances drawn into it instead). `Offscreen` targets have `COPY_DST`, as window surfaces do. | On the Intel UHD 770, the window and canvas backgrounds under Kelvin's board took about 5 ms of the 10 ms UI pass of a pan frame, and the side panels about 1 to 1.5 ms of what was left; every pixel that shows meets the same instances in the same order, so the frame is the same. |
| `src/render/occlusion.rs` | A kept region whose instances changed only in one run in the middle draws again inside the pixels that the old and the new run reach, not the whole region. The region check compares in place and reuses its lists: a frame without a change copies and allocates nothing. The cull takes a rounded rectangle's wide band and tall band as two occluders. | The status bar's coordinate text changes on each frame of a gesture; Kelvin's side panels hid the shadows under them only inside their corner inset. Every pixel inside a scissor meets the same instances in the same order, so the frame is the same. |
| `src/render/layers.rs`, `src/render/layers/plan.rs`, `src/render/layers/plan_tests.rs` | A layer records the edges of what its members draw (`content`), without its own rectangle, and its composite draws inside a scissor on them (not for a turned, free, blurred or cached layer, nor with springs or a native surface). | Kelvin's drag overlay is a layer of the whole canvas around a few triangles; its composite shaded 1.26 Mpx a frame. Outside the content the layer's texel is zero, and a zero source leaves the target as it is. |
| `src/render/replay.rs`, `src/render.rs`, `src/render/pipelines.rs` | Shadows, plain rectangles and segments of the window's pass that are equal to the previous frame's (the common start and end of the two lists) are drawn from a kept `Rgba32Float` texture: each is drawn once with the uber pipeline into a scratch target of the window's size, its pixels are copied into the texture, and the frame pass draws a quad that returns those 32-bit values. Kept instances are found by a map from their bytes. A layout of at most 512 instances is made at once; a larger one waits for 8 frames without a change. Only on an integrated adapter (`wgpu::Device::adapter_info`), with `keep_opaque_regions` (drawn with `draw_with`), without LCD text, springs, backdrop reads, byte sources or native surfaces. | On the Intel UHD 770 the uber shader costs about 2 ns a pixel; the bars, the toolbar and their shadows over Kelvin's board, and the grid during a click or a drag, do not change. On the RTX 4070 Ti the kept texture made a drag slower (1.26 ms against 0.64 to 0.97 ms), so a discrete adapter draws with the uber shader. The blend unit gets the same source value and the same target value, so it writes the same bytes. |
| `src/window.rs` | `present_mode`: the environment variable `RUNE_PRESENT_MODE` (`fifo`, `mailbox`, `immediate`, `auto-vsync`, `auto-no-vsync`) picks the present mode of the surface when the surface supports it. | A 60 Hz display cannot show more than 60 frames per second with `AutoVsync` (row Rendering: present mode). |

Not changed, because Rune has it already: the repeat flag of a key event is `Tx::key_repeat()`, and styled spans in the text
input are `El::spans` on `text_input`.
