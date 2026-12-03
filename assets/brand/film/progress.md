# Kelvin intro film: progress

Concept "Pour": a drawing becomes a real board. One take, 10 s, 60 fps, 1920x804.
Beats: crosshair 0-1.2 s, blueprint 1.2-3.1 s, dive and routing 3-4.6 s, copper flood 4.6-7.3 s,
light sweep 7.0-8.4 s, crane up and sheen 8.4-10 s.

## Files
- `data/wordmark-source.png`: the owner's wordmark image (2026-11-19).
- `src/prep_letters.py`: traces the image; writes `data/letters.png` (R sdf, G flood time, B outline order) and `data/layout.json`.
- `src/prep_board.py`: routes the board; writes `data/board.png` (R covered-track sdf, G exposed-copper sdf, B time/10) and `data/blueprint.png` (R ink, G ink time/10, B silk).
- `src/scene.py`: builds the whole Blender 4.2 scene (Cycles, OptiX, adaptive displacement on one plane) and renders frames. Renders skip frames that exist.
- `src/sheet.py`: contact sheet of frames.

## Commands
- Bake: `python src/prep_letters.py && python src/prep_board.py`
- Stills: `blender -b -P src/scene.py -- --frames 318,600 --scale 50 --samples 32 --dicing 2 --no-blur --out <dir>`
- Final: `blender -b -P src/scene.py -- --range 0 600 2 --scale 100 --samples 64 --dicing 1 --out out/final`, then `--range 1 599 2` for 60 fps.
- Encode: `ffmpeg -framerate 60 -i out/final/f_%04d.png -vf "vignette=PI/5,noise=alls=4:allf=t,format=yuv420p" -c:v libx264 -crf 16 out/kelvin-intro.mp4`

## State (2026-11-19 21:40)
- Done: trace, board layout, scene, three look passes judged from stills, motion preview `out/preview-v2.mp4` (960x402, 30 fps).
- Done: full-size render, 601 frames in `out/final` (64 samples, dicing 1, about 17 s per frame, no error in either log).
- Delivered: `out/kelvin-intro-v1-60fps.mp4` (1920x804, 60 fps, 26.7 MB) and `out/kelvin-intro-v1-30fps.mp4` (59 MB). Contact sheets: `out/final-sheet.png`, `out/final-odd-sheet.png`.
- Waiting: owner review of v1.
- Faults seen in v1: the first 1.2 s are slow (only the crosshair moves); the copper is dull for about 0.5 s after the sweep; no "check passed" moment after the sweep; a few dust specks remain in the final lockup; no sound.
- Not started: sound, the live hand-over into the app, a real `kelvin.kicad_pcb` of the wordmark, the title-block card.

## Facts worth keeping
- Board material must have `cycles.emission_sampling = "NONE"`: with it on, the light tree over the diced emissive plane costs 49 s per frame.
- Image textures are written without a vertical flip.
