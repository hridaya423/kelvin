#!/bin/bash
# Usage: pf-drc-message-compare.sh <reference kelvin> <candidate kelvin> <scratch> <boards dir> <board>...
# Runs `kelvin pcb drc` (json and report, with and without --all-track-errors; with --schematic-parity too
# where a schematic stands beside the board) and `kelvin ax check --json` of both programs on a copy of each
# board under every rule set below and compares the bytes. The normaliser removes dates and run times and
# masks uuids that the board file does not hold (the outline marker draws one).
# Run one instance per scratch folder.
set -u
ref=$1; cand=$2; scratch=$3; boards=$4; shift 4
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$scratch"
rm -f "$scratch/manifest.txt"
export KELVIN_REF=${KELVIN_REF:-D:/kelvin/ref} KELVIN_OFFLINE=1
declare -A RULES
RULES[none]=""
RULES[zoneonly]='(version 1)
(rule zoneonly (condition "B.Type == '"'"'Zone'"'"'") (constraint clearance (min 0.8mm)))'
RULES[nonzone]='(version 1)
(rule vias (condition "A.Type == '"'"'Via'"'"' && B.Type == '"'"'Via'"'"'") (constraint clearance (min 0.5mm)))'
RULES[restricted]='(version 1)
(rule width (constraint track_width (min 0.2mm)))
(rule length (constraint track_segment_length (min 0.5mm)))
(rule angle (constraint track_angle (min 120)))
(rule via (constraint via_diameter (min 0.7mm)))
(rule hole (constraint hole_size (min 0.4mm)))
(rule ring (constraint annular_width (min 0.2mm)))
(rule height (constraint text_height (min 0.8mm)))
(rule thickness (constraint text_thickness (min 0.1mm)))'
same=0; differ=0; failed=0
normalise() { python "$here/pf-drc-message-normalise.py" "$1" "$2"; }
run_one() {
  local label=$1 dir=$2 stem=$3
  local out=$scratch/out; rm -rf "$out"; mkdir -p "$out"
  for which in ref cand; do
    local bin=$ref; [ $which = cand ] && bin=$cand
    local d=$scratch/work; rm -rf "$d"; mkdir -p "$d"; cp -r "$dir"/. "$d"/
    [ -n "${RULESET:-}" ] && [ "${RULESET}" != existing ] && { if [ "${RULES[$RULESET]}" = "" ]; then rm -f "$d/$stem.kicad_dru"; else printf '%s\n' "${RULES[$RULESET]}" > "$d/$stem.kicad_dru"; fi; }
    local pcb=$d/$stem.kicad_pcb
    local variants=("report:" "report:--all-track-errors" "json:" "json:--all-track-errors --severity-all")
    [ -f "$d/$stem.kicad_sch" ] && variants+=("report:--schematic-parity" "json:--schematic-parity --all-track-errors --severity-all")
    for variant in "${variants[@]}"; do
      local format=${variant%%:*} flags=${variant#*:}
      local name=$format$(echo "$flags" | tr -d ' -')
      timeout 900 "$bin" pcb drc --format "$format" $flags --output "$out/$which-$name.txt" "$pcb" > "$out/$which-$name.log" 2>&1
      normalise "$out/$which-$name.txt" "$pcb" > "$out/$which-$name.cut" 2>/dev/null
    done
    ( cd "$d" && timeout 900 "$bin" ax check --json --project "$pcb" > "$out/$which-check.txt" 2> "$out/$which-check.log" )
    normalise "$out/$which-check.txt" "$pcb" > "$out/$which-check.cut" 2>/dev/null
  done
  for f in "$out"/ref-*.cut; do
    n=$(basename "$f" | sed 's/^ref-//')
    if [ ! -s "$f" ] && [ ! -s "$out/cand-$n" ]; then echo "FAILED  $label $n (both empty)"; failed=$((failed+1)); continue; fi
    case $n in
      check.cut) wanted='"check":"drc"' ;;
      json*) wanted='"violations"' ;;
      *) wanted='Found [0-9]* DRC violations' ;;
    esac
    if ! grep -q "$wanted" "$f"; then echo "FAILED  $label $n (not a DRC result): $(head -c 200 "$f")"; failed=$((failed+1)); continue; fi
    echo "$label $n $(wc -c < "$f") $(cksum < "$f" | cut -d' ' -f1)" >> "$scratch/manifest.txt"
    if cmp -s "$f" "$out/cand-$n"; then same=$((same+1)); else differ=$((differ+1)); mkdir -p "$scratch/diffs"; cp "$f" "$scratch/diffs/${label//\//_}-$n.ref"; cp "$out/cand-$n" "$scratch/diffs/${label//\//_}-$n.cand"; echo "DIFFERS $label $n ($(wc -c < "$f") vs $(wc -c < "$out/cand-$n") bytes)"; diff "$f" "$out/cand-$n" | head -6; fi
  done
}
for board in "$@"; do
  for RULESET in ${RULESETS:-existing none zoneonly nonzone restricted}; do
    if [ -d "$boards/$board" ]; then dir=$boards/$board; stem=$(basename "$(ls "$dir"/*.kicad_pro | head -1)" .kicad_pro); else continue; fi
    [ $RULESET = existing ] && ! ls "$dir"/*.kicad_dru > /dev/null 2>&1 && continue
    run_one "$board/$RULESET" "$dir" "$stem"
  done
done
for f in "$here"/pf-drc-message-boards/*.kicad_pcb; do
  stem=$(basename "$f" .kicad_pcb)
  d=$scratch/crafted-$stem; rm -rf "$d"; mkdir -p "$d"; cp "$here/pf-drc-message-boards/$stem".* "$d"/
  RULESET=existing; run_one "crafted/$stem" "$d" "$stem"
done
echo "message compare: $same identical, $differ differ, $failed failed"
