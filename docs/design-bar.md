# Kelvin design bar

This file is the standard that every change to the interface must meet. The look and the motion tokens are in the section "Experience design" of `docs/plans/2026-11-16-agent-native-eda.md`. This file adds the rules of behaviour and the gate that enforces them.

The owner set the bar on 2026-11-18: Kelvin must feel like the most pleasant software that a hardware engineer uses. KiCad is the function list, not the model of interaction. Parity means that every KiCad capability is reachable and that the KiCad keymap works. It does not mean that Kelvin copies KiCad's dialogs, toolbars, or batch runs.

## Skills

Load `design-engineering` first for every interface task. Then load `product-design` for an interaction decision, `emil-design-eng` for motion, and `design-slop` (audit mode) before a merge. Use `gather` for references only: its component libraries are for React, and Kelvin uses Rune.

## 1. Response comes first

- The canvas answers the pointer in the next frame. Engine work never blocks the interface thread for more than one frame.
- Work that takes longer than 100 ms shows progress and has a cancel command.
- Frequency decides motion:

| How often the user does it | Motion |
| --- | --- |
| 100 times a day or more: tool change, hotkey action, palette open and close, selection, layer change, snap | None. The result appears in the next frame. |
| Tens of times a day: hover, list navigation | `FAST` only |
| Occasional: dialog, side panel, toast, proposal card | Enter on `MODERATE` or `SLOW`; the exit is one tier quicker |
| Rare: first run, intro, a board that becomes clean in DRC | Delight is permitted |

- An action that the keyboard starts has no animation.
- Nothing enters from scale 0. An entering surface starts at scale 0.95 and opacity 0.
- A popover grows from its trigger. A dialog grows from the centre.
- Each pressable control scales to 0.97 while it is pressed.
- The first tooltip has a delay. The next tooltips appear immediately while the pointer stays in the same group.
- Each motion can be interrupted and retargeted. A drag follows the pointer 1:1, captures the pointer, and carries its velocity into the release.
- Reduced motion keeps fades and removes travel.

## 2. Interaction decisions

- Every edit can be undone. Therefore a reversible action has no confirmation dialog. Only an action that history cannot undo gets one (for example, an overwrite of a file outside the project), and it names the object and the consequence.
- A control label names the action and its scope: "Delete 3 tracks", not "OK".
- A function is placed where the user's task needs it (inspector, canvas, palette), not where KiCad's menu or dialog has it. Placement is structure and is expensive to change later: decide it when the function is built, not in the polish phase.
- Inline comes before modal. Properties change in the inspector or in place on the canvas. A dialog is for a task with its own flow (plot, fab output, board setup). No dialog opens above another dialog.
- Design every state that the user can reach, not only the full one: no project, empty board, load in progress, load failed, very large board, missing library, missing font, missing 3D model, agent connected, agent lost, proposal pending, check in progress, and a filter with zero results (this is a different state from an empty list).
- An error names the file or object, the cause, and one command that recovers.
- Each flow completes with the keyboard alone, with visible focus. Each pointer gesture has a command equivalent.
- One name for each object in the interface, the CLI, the MCP tools, and the documents. Use KiCad's terms.
- The user's input is never lost. Text in a field survives when its panel closes. The command log restores the session after a crash.

## 3. Visual discipline

- Tokens only. No colour, radius, spacing, type size, or duration literal exists outside `crates/app/src/theme`.
- One accent. One radius system with concentric nested corners. Three elevations. A shadow only on a surface that floats. A hairline only where it organises content.
- These fail review: a gradient, glow, or glass effect as decoration; a purple or blue wash; an emoji as an icon; a pill without a fact in it; a row of icon cards; uppercase labels with letter-spacing; invented sample data in a panel; a layout that centres everything.
- Density is high and calm. Numbers use tabular figures. Coordinates, references, and net names use the mono face. Elements share edges.
- Text and hairlines sit on the pixel grid at scale factors 1.0, 1.5, and 2.0.
- One icon family with one stroke weight.
- Interface text uses sentence case and concrete verbs.

## 4. The canvas

- Zoom holds the point under the cursor. Pan has inertia. The target is 120 frames per second on the largest corpus board.
- A snap shows its target before the user commits.
- The cursor shows the state of the active tool.
- A preview is the real result: a route preview is the track that the router will place, with live clearance.
- An agent's change arrives as a ghost that the user accepts or rejects.

## 5. The first pass and the owner's phase

The owner, 2026-11-19: "the starting point should still be the best the model can do by its own with the skills, like thinking of really deep UX and stuff like that, about the user, and most conviencnce and beauty to user. and then ill be using it hard, and giving you full direction to do the high bar."

"Polish later" does not permit a weak first pass. Each interface slice is the best that its agent can make on its own, on the first pass. The owner's later phase raises a high start to the top bar. It does not repair a mess.

For each slice that touches `crates/app` or a render scene, the agent does these steps in this order:

1. **Skills.** Load `design-engineering` first, then `product-design` for the interaction decision, and `emil-design-eng` for motion and detail.
2. **The user's task, before the code.** Write in a few lines in the progress file of the scope: who does this task, how often, and what the shortest path is. KiCad's dialog layout is the list of functions. It is not the model of the interface.
3. **The build.** Meet all of sections 1 to 4. Design every state that the user can reach (empty, loading, error, disabled, selected, edited, long text, many rows). Make the flow complete with the keyboard.
4. **The look.** Write `--snap` PNG files for each state that the slice touches, open them, list the faults against this file, and correct them.
5. **The audit.** Run `design-slop` in audit mode on the snapshots before the report. The report lists the snapshot files and the faults that were corrected.

At the merge the orchestrator judges the snapshots of each interface slice against this file. It sends a slice back when the slice is a copy of KiCad's dialog with no thought about the user's task, or when it shows a hard fail of section 3.

One honest best pass for each slice, then the next slice. Parity speed is the priority between slices, not inside a slice.

These items wait for the owner's phase, which starts after full parity and which the owner directs in person: repeated polish loops on finished slices, the reference collection of section 6, the wordmark, and the intro film of section 7. At parity the orchestrator reports and waits. Before each release: a `design-slop` audit of all snapshot scenes, and a keyboard-only pass through the main flows.

## 6. References

This collection waits for the owner's phase (section 5). The app lane collects three to six references with one named takeaway each when the owner starts that phase, and records them here. Candidates that are not checked yet: Linear, Raycast, Figma, Zed, the Blender 4 viewport, Rive, Flux, Horizon EDA.

## 7. Intro film (late item)

Kelvin gets a cinematic intro for the first run after the editor is complete; the work is part of the owner's phase (section 5). The owner's direction: a blueprint look, futuristic, built around the Kelvin wordmark. The reference for the level is the onboarding film of the owner's project `slashy-local`. The film plays one time, the user can skip it, and its last frame becomes the first-run screen. Load `video` for this work.

### What the reference film does (study of 2026-11-18)

- **A scripted 3D film.** One Python script builds the whole Blender scene from nothing, and the physics is baked to a file, so any machine renders the same film again. No hand-made scene file is kept.
- **One continuous take of 7.8 seconds.** 2112 x 960 at 30 frames per second, no cuts. The story comes from timed changes of light, focus, and camera: a low camera with a small sway, a rack focus to the hero object, a crane up, and a dive into the last frame.
- **Real depth and material.** A 30 mm lens at f/2, volumetric haze, floating dust, motion blur, bloom, film grain, and a vignette. Flat shapes with faked blur were tried first and the owner rejected them as sloppy.
- **A subject from the product.** The film shows the product's own object (letters, for a mail client). The Kelvin equivalent is the board: copper, traces, and the blueprint sheet.
- **The hand-over.** The film fades to the colour of the first screen. Then the mark stamps in with an overshoot, the wordmark wipes in, a greeting is typed, and the mark flies to its place in the first screen. The first screens reuse the rendered material of the film.
- **Respect for the user.** Any key or click skips it with a short fade. It plays one time. The first screen appears alone if the film cannot start in 1.6 seconds or if reduced motion is on.
- **No sound.** The reference film is silent. If the Kelvin film gets sound, load `real-sound` and `earshot`.
- **The owner's method for quality.** A fresh critic compares each piece blind against the first-run flows of the best products (Arc and Raycast for the reference), and the work repeats until it wins.
