# v0.2 lane `parts`

State: in work. Branch `lane/parts`, worktree `kelvin-wt/parts`, builds on the PC through `~/kelvin-build/pc-sh parts`.

## For the orchestrator

1. `sh C:/kelvin-build/user-files-check` reports "USER KICAD SETTINGS FILES CHANGED: now 2026-11-20 01:23:13 2026-11-24 22:24:35, baseline 2026-11-20 01:23:13 2026-11-21 14:45:02". The write time is 2026-11-24, ten days before this lane's first `kicad-cli` call, and it was the same after every later call of this lane. This lane's calls all went through the wrapper `C:/kelvin-build/kcli` (with `T=D:/kelvin/build/tmp-v02-parts`):
   - `timeout 120 sh C:/kelvin-build/kcli sym upgrade --force -o $T/k/up/sym_out.kicad_sym $T/k/up/kelvin-parts.kicad_sym`
   - `timeout 120 sh C:/kelvin-build/kcli fp upgrade --force -o $T/k/up/out.pretty $T/k/up/kelvin-parts.pretty`
   - `timeout 180 sh C:/kelvin-build/kcli sym export svg -o $T/k/sym libs/kelvin-parts.kicad_sym` (and the same into `$T/k2/sym`)
   - `timeout 180 sh C:/kelvin-build/kcli fp export svg -o $T/k/fp -l "F.Cu,F.Mask,F.SilkS,F.Fab,F.CrtYd,F.Paste" libs/kelvin-parts.pretty` (and the same into `$T/k2/fp`)
   Nothing of the user's was repaired or touched.
2. Licence point for the release: every EasyEDA API reply carries a `license` field (copyright JLCEDA/EasyEDA; it asks that the source is named as "JLCEDA/EasyEDA Official Library" with links to https://lceda.cn/ and https://easyeda.com, and that the notice stays). Kelvin writes the source into a hidden `Source` field of every imported symbol, and the recorded test replies keep the notice. Whether recorded replies may stay in a GPL repository is a decision for the owner.
