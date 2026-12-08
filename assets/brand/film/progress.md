# Kelvin intro film: progress

Concept "Pour", version 3 (2026-12-07): the look of the website. A white matte ceramic slab; the wordmark and the board are milled into it; molten copper floods the channels and cools. One take, 8 s, 60 fps, 1920x1200 (16:10, the shape of the app's default window, 1440x900), no text overlay.
Beats: copper-ink crosshair and pencil grid 0-0.8 s, the outline of the wordmark is engraved 0.8-3.0 s, the pocket floor sinks 2.75-3.7 s, the tracks are milled 3-4.6 s, copper flood 4.6-6.5 s (tracks pour 1.3 s after they are milled; a letter cools in 1.5 s), light glint on the copper 6.4-7.7 s, rest on the cooled wordmark at 8 s. The camera rises the whole time and looks down (tilt at most about 7 degrees, no rotation).

Earlier versions:
- Version 1 (dark board, blue blueprint lines, 10 s, 1920x804): `out/kelvin-intro-v1-60fps.mp4` and the `kelvin-intro.mp4` of git history.
- Version 2 (the ceramic look with version 1's camera, which dives to a grazing angle during the pour; 10 s, 1920x804, with a temperature readout): `out/kelvin-intro-v2-dive.mp4`, its scene `out/scene_v2_dive.py`. Its frames are deleted.

## The owner's decisions (2026-12-07)
- "i like the website theme a bit more": the film takes the website's look.
- "the light feels too strong, looks almost very sloppy": matte ceramic, no glare.
- The camera stays up after 2 s and the copper fills while it looks down, with no sideways move (the owner's proposal; stills confirmed it: the whole wordmark stays readable during the pour).
- "it doesnt need to be 10s ... 7 or 8 s if the ending is just held": 8 s.
- "dont need to add readout let it be clean": no temperature readout.

## Files
- `data/wordmark-source.png`: the owner's wordmark image (2026-11-19).
- `src/prep_letters.py`: traces the image; writes `data/letters.png` (R sdf, G flood time, B outline order) and `data/layout.json`.
- `src/prep_board.py`: routes the board; writes `data/board.png` (R covered-track sdf, G exposed-copper sdf, B time/10) and `data/blueprint.png` (R ink, G ink time/10, B silk). "Covered" tracks are dry milled grooves and "exposed" ones are filled with copper.
- `src/scene.py`: builds the whole Blender 4.2 scene (Cycles, OptiX, adaptive displacement on one plane) and renders frames. Renders skip frames that exist. On the PC it is `D:/kelvin/brand/film/src/scene_v3.py`; the PC's `scene.py` is version 1 and `scene_v2.py` is version 2.
- `src/sheet.py`: contact sheet of frames.

## Commands (PC, Git Bash over `ssh -o ControlPath=none win-pc`, in `D:/kelvin/brand/film`, `TMP` and `TEMP` set to `out/tmp`)
- Blender: `"/c/Program Files/Blender Foundation/Blender 4.2/blender.exe"` (4.1 is installed too and writes nothing).
- Stills: `blender -b -P src/scene_v3.py -- --frames 150,330,480 --scale 50 --samples 48 --dicing 1.5 --out D:/kelvin/brand/film/out/<dir>` (`--out` absolute; about 4 s each; `--height 804` gives the old letterbox shape)
- Final: `--range 0 480 2 --scale 100 --samples 64 --dicing 1 --out D:/kelvin/brand/film/out/v3-final`, then `--range 1 479 2`
- Frames to the MacBook: `ssh -o ControlPath=none win-pc 'cd D:/kelvin/brand/film/out/v3-final && tar -cf - f_*.png' | tar -xf -`
- Encode (MacBook): `ffmpeg -framerate 60 -i v3-final/f_%04d.png -vf "noise=alls=2:allf=t,scale=out_color_matrix=bt709:out_range=tv,format=yuv420p" -c:v libx264 -crf 18 -preset slow -profile:v high -level 4.2 -colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv -movflags +faststart kelvin-intro.mp4`
- README preview `.github/assets/intro.webp`: Pillow, every third frame, centre crop to 2.39:1, 960x402, `quality=72, method=6, duration=50` (ffmpeg on the MacBook has no animated WebP encoder).
- Stop a render: stop the `blender.exe` whose command line names `scene_v3.py`, by process id. Other `blender.exe` processes on the PC belong to another project of the owner.

## Look decisions
- View transform Standard, exposure 0: the ceramic sits near 0.88. AgX washed the molten copper to white.
- The ceramic is matte (roughness 0.74, specular 0.14) and no light is visible to glossy rays except the sweep bar (strength 170; at 320 it was a white patch on the letters seen from above).
- Copper reflects a card plane above the scene (soft bands, visible to glossy rays only); without it polished copper in a white room is flat.
- Molten copper: emission ramp deep red, orange, amber `(1.0, 0.36, 0.05)` only above heat 0.90, varied by the ripple noise; the base colour darkens when hot. A brighter top colour reads as flat lemon yellow from above.
- The pocket is cut in two steps (outline channel, then the floor sinks inward by distance): cutting by outline order alone left ragged cliffs across the letters.

## In the app
- `crates/app/src/intro.rs` plays the film with `SurfaceFit::Fill` (it covers the window; a window of another shape crops the film around its centre) on the porcelain `well` colour, with the skip hint in porcelain `ink_muted`. Before version 3 it was `Fit` on black with a white hint.
- `xtask package` copies `assets/brand/film/kelvin-intro.mp4` to `<stock>/intro/`. `KELVIN_INTRO_FILM` names a film for a development run; the scene `intro` shows it headless.

## Facts worth keeping
- Board material must have `cycles.emission_sampling = "NONE"`: with it on, the light tree over the diced emissive plane costs 49 s per frame.
- Image textures are written without a vertical flip.
- ffmpeg on the PC has no glob input; copy frames to the MacBook to encode, or use a numbered pattern.
- Rune reads the film's colour matrix tag and assumes BT.709 without one (`vendor/rune/src/native_surface`): encode with the BT.709 matrix and tag it.

## State (2026-12-07)
- Done: `kelvin-intro.mp4` is version 3: H.264 High, level 5.0 (1920x1200 at 60 fps is above level 4.2), 481 frames, 8.02 s, 4.38 MB, BT.709 tagged. All 481 frames are in `D:/kelvin/brand/film/out/v3-final` (even and odd frames were two runs; the mean brightness shows no step between them). `out/v3-sheet.png` is the contact sheet of the encoded file, `out/v3-last-frame.png` its last frame.
- Done: `.github/assets/intro.webp` (960x402, 161 frames, 1.29 MB) and the README's alt text are from version 3.
- Done: `crates/app/src/intro.rs` (see "In the app"). Proof: a debug build of the app with this change (PC, `cargo build --bin kelvin-app`, 6 min 57 s, in a throwaway worktree that is deleted again) ran the scene `intro` headless with the film: `--size 1440x900 --at 0.2, 2.5, 5.5, 6.5, 7.9` (`out/v3-in-app.png`: the film covers the window, the hint is readable) and at 1920x1080 and 1100x900 (`out/v3-in-app-sizes.png`: the wordmark stays whole).
- Not done: nothing is committed. Nobody has watched the film play in a window (the checks are headless snapshots). No package was rebuilt: a release built after the commit carries the new film. The first frame is empty ceramic, darker than the rest (the key light fades in over 0.7 s).
