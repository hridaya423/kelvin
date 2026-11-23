#!/bin/bash
# Record PNS regression logs with pcbnew 10.0.8 in a container. Written 2026-11-23, never run.
#
# Limits (the relay's rules; do not change them):
#   - one container at a time;
#   - memory limit 4 GB (docker run --memory 4g --memory-swap 4g);
#   - one mounted folder: C:/kelvin-build/tmp-checks/pns-logs, mounted at /work;
#   - no file of the user in that folder: the board sources are copied in from
#     D:/kelvin/ref/kicad/qa/data/pcbnew by the relay, nothing else;
#   - Docker starts only after the orchestrator writes "the slot is yours" (ruling of 2026-11-23 17:02):
#     one container at a time over all lanes, and the orchestrator gives out the slot. Until then no
#     Docker command and no pull. The PNS logs get the first slot;
#   - one pull per image, then remove the image when the row is verified (docker image rm);
#   - nothing touches the MacBook Pro;
#   - the image is pinned by digest: kicad/kicad@sha256:3f4a01786dfbe803a65f345c3342b765db9add913f5e9448f8356793714ddc34. The relay reads the digest
#     once with the pull and writes it into KELVIN_IMAGE_DIGEST. The script stops without it.
#
# Start, run by the relay (this script does not start Docker):
#   docker run --rm --memory 4g --memory-swap 4g --network none \
#     -e KELVIN_IMAGE_DIGEST=<DIGEST> \
#     -v C:/kelvin-build/tmp-checks/pns-logs:/work \
#     --entrypoint /bin/bash kicad/kicad@sha256:3f4a01786dfbe803a65f345c3342b765db9add913f5e9448f8356793714ddc34 /work/record.sh [case ...]
# With --network none the packages must be in the image already (xvfb xdotool imagemagick
# tesseract-ocr). Otherwise build an image FROM the pinned one with them, and pin that one.
#
# Input in /work: record.sh, src/ (the board sources of cases.md, by the short names SHOVE, DRAG,
# BACK, VIA: <name>.kicad_pcb and <name>.kicad_pro; SKEW: SKEW.kicad_pcb and SKEW.kicad_pro) and
# old/<case>.log (the KiCad 7 logs, for the mouse paths).
# Output in /work/out/<case>/: pns.log pns.dump pns.kicad_pro pns.settings, and /work/out/tests.lst.

set -u
WORK=/work
OUT=$WORK/out
SCREEN_W=1920
SCREEN_H=1080
DISPLAY=:99
export DISPLAY

case "${KELVIN_IMAGE_DIGEST:-}" in
    [0-9a-f]*) [ "${#KELVIN_IMAGE_DIGEST}" -eq 64 ] || { echo "KELVIN_IMAGE_DIGEST must be 64 hex digits"; exit 2; } ;;
    *) echo "KELVIN_IMAGE_DIGEST is not set: the image must be pinned by digest"; exit 2 ;;
esac

for tool in Xvfb xdotool import convert tesseract python3 pcbnew; do
    command -v "$tool" > /dev/null || { echo "missing in the container: $tool"; exit 2; }
done

# name | board | mode (0 mark, 1 shove, 2 walkaround) | operation | key | old log
CASES='
simple_shove1|SHOVE|1|route|x|simple_shove1
simple_drag_shove1|DRAG|1|drag|d|simple_drag_shove1
backspace1|BACK|1|backspace|x|backspace1
via_drag_walkaround1|VIA|2|drag|g|via_drag_walkaround1
route_walkaround1|SHOVE|2|route|x|simple_shove1
route_mark1|SHOVE|0|route|x|simple_shove1
drag_free1|DRAG|1|drag|g|simple_drag_shove1
via_drag_shove1|VIA|1|drag|g|via_drag_walkaround1
via_toggle1|BACK|1|viatoggle|x|backspace1
diffpair_shove1|SKEW|1|diffpair|6|-
diffpair_walkaround1|SKEW|2|diffpair|6|-
multidrag1|DRAG|1|multidrag|d|simple_drag_shove1
'

mkdir -p "$OUT"
rm -f "$OUT/tests.lst"

CONFIG=$HOME/.config/kicad/10.0
mkdir -p "$CONFIG"
printf 'EnableRouterDump=1\n' > "$CONFIG/kicad_advanced"

Xvfb "$DISPLAY" -screen 0 ${SCREEN_W}x${SCREEN_H}x24 > "$WORK/xvfb.log" 2>&1 &
XVFB=$!
trap 'kill $XVFB 2> /dev/null' EXIT
sleep 2

pad_of_net() {
    python3 - "$@" << 'PY'
import math, re, sys
board, net, near_x, near_y = sys.argv[1], sys.argv[2], float(sys.argv[3]), float(sys.argv[4])
text = open(board, encoding="utf-8").read()
best = None
for block in re.split(r"\n\t\(footprint ", text)[1:]:
    at = re.search(r"\n\t\t\(at ([-\d.]+) ([-\d.]+)(?: ([-\d.]+))?\)", block)
    fx, fy, angle = float(at[1]), float(at[2]), float(at[3] or 0)
    for pad in re.finditer(r"\n\t\t\(pad \"[^\"]*\" \w+ \w+\n\t\t\t\(at ([-\d.]+) ([-\d.]+)(?: ([-\d.]+))?\)(.*?)\n\t\t\)", block, re.S):
        if f'(net {net}' in pad[4] or f'"{net}"' in pad[4]:
            px, py = float(pad[1]), float(pad[2])
            c, s = math.cos(math.radians(angle)), math.sin(math.radians(angle))
            x, y = fx + px * c + py * s, fy - px * s + py * c
            d = math.hypot(x - near_x, y - near_y)
            if best is None or d < best[0]:
                best = (d, x, y)
print(f"{best[1]:.4f} {best[2]:.4f}")
PY
}

make_skew_board() {
    python3 - "$1" "$2" << 'PY'
import re, sys
text = open(sys.argv[1], encoding="utf-8").read()
text = re.sub(r"\n\t\((segment|via) .*?\n\t\)", "", text, flags=re.S)
open(sys.argv[2], "w", encoding="utf-8").write(text)
PY
}

# Pixel mapping. The window is fixed (no window manager, one size), so "zoom to fit" (Home) gives one
# mapping per board. Two probe points are read from the status bar with OCR.
calibrate() {
    xdotool key Home
    sleep 2
    local points="400,300 1400,800"
    local board_points=""
    for p in $points; do
        xdotool mousemove "${p%,*}" "${p#*,}"
        sleep 1
        import -window root "$WORK/shot.png"
        convert "$WORK/shot.png" -crop 420x24+$((SCREEN_W - 440))+$((SCREEN_H - 26)) -resize 400% -colorspace Gray "$WORK/status.png"
        local text
        text=$(tesseract "$WORK/status.png" - --psm 7 2> /dev/null | tr -d '\n')
        local xy
        xy=$(echo "$text" | grep -o 'X *-\?[0-9.]*  *Y *-\?[0-9.]*' | head -1 | tr -dc '0-9. \-' )
        [ -n "$xy" ] || { echo "calibration read fails: '$text'"; return 1; }
        board_points="$board_points $p,$(echo $xy | tr ' ' ',')"
    done
    python3 - $board_points << 'PY' > "$WORK/map.txt"
import sys
(px1, py1, bx1, by1), (px2, py2, bx2, by2) = [[float(v) for v in a.split(",")] for a in sys.argv[1:3]]
sx, sy = (px2 - px1) / (bx2 - bx1), (py2 - py1) / (by2 - by1)
print(sx, px1 - bx1 * sx, sy, py1 - by1 * sy)
PY
}

to_pixel() {
    read -r sx ox sy oy < "$WORK/map.txt"
    python3 -c "print(round($sx * $1 + $ox), round($sy * $2 + $oy))"
}

move_mm() { xdotool mousemove $(to_pixel "$1" "$2"); sleep 0.15; }

click_mm() { move_mm "$1" "$2"; xdotool click 1; sleep 0.3; }

save_log() {
    local dir=$1
    xdotool key 0
    sleep 2
    xdotool type --delay 40 "$dir/pns.log"
    sleep 1
    xdotool key Return
    sleep 3
}

CURRENT_MODE=1

set_mode() {
    local want=$1
    local presses=$(( (want - CURRENT_MODE + 3) % 3 ))
    for _ in $(seq 1 "$presses"); do xdotool key shift+r; sleep 1; done
    CURRENT_MODE=$want
}

waypoints() {
    python3 - "$1" "$2" << 'PY'
import sys
step = int(sys.argv[2])
moves = 0
for line in open(sys.argv[1]):
    f = line.split()
    if not f or f[0] != "event":
        continue
    kind = f[3]
    if kind in ("0", "1", "2"):
        print(kind, int(f[1]) / 1e6, int(f[2]) / 1e6)
    elif kind in ("6",):
        print("6 0 0")
    elif kind == "3":
        moves += 1
        if moves % step == 0:
            print("3", int(f[1]) / 1e6, int(f[2]) / 1e6)
PY
}

record_case() {
    local name=$1 board=$2 mode=$3 op=$4 key=$5 old=$6
    local dir=$OUT/$name
    mkdir -p "$dir"
    local file=$WORK/board-$name.kicad_pcb
    if [ "$board" = SKEW ]; then
        make_skew_board "$WORK/src/SKEW.kicad_pcb" "$file"
    else
        cp "$WORK/src/$board.kicad_pcb" "$file"
    fi
    cp "$WORK/src/$board.kicad_pro" "$WORK/board-$name.kicad_pro"

    pcbnew "$file" > "$WORK/pcbnew-$name.log" 2>&1 &
    local app=$!
    sleep 20
    xdotool mousemove $((SCREEN_W / 2)) $((SCREEN_H / 2)) click 1
    calibrate || { echo "SKIP $name: calibration"; kill $app; wait $app 2> /dev/null; return; }
    set_mode "$mode"

    case $op in
        route | backspace | viatoggle)
            local first=1 fixes=0
            while read -r kind x y; do
                case $kind in
                    0) move_mm "$x" "$y"; xdotool key "$key"; sleep 0.5 ;;
                    2) click_mm "$x" "$y"; fixes=$((fixes + 1))
                       if [ "$op" = viatoggle ] && [ "$fixes" = 4 ]; then xdotool key v; sleep 0.5; fi ;;
                    6) [ "$op" = backspace ] && { xdotool key BackSpace; sleep 0.3; } ;;
                    3) move_mm "$x" "$y" ;;
                esac
            done < <(waypoints "$WORK/old/$old.log" 5)
            ;;
        drag)
            while read -r kind x y; do
                case $kind in
                    1) move_mm "$x" "$y"; xdotool key "$key"; sleep 0.5 ;;
                    3) move_mm "$x" "$y" ;;
                esac
            done < <(waypoints "$WORK/old/$old.log" 2)
            ;;
        multidrag)
            move_mm 125 18; xdotool mousedown 1; move_mm 133 30; xdotool mouseup 1; sleep 0.5
            move_mm 129.825 21.255; xdotool key "$key"; sleep 0.5
            for step in $(seq 1 20); do move_mm "$(python3 -c "print(129.825 + 0.2 * $step)")" 21.255; done
            ;;
        diffpair)
            read -r ax ay <<< "$(pad_of_net "$file" '/NET_3P' 74.97 84.86)"
            read -r bx by <<< "$(pad_of_net "$file" '/NET_3N' 75.01 87.89)"
            read -r cx cy <<< "$(pad_of_net "$file" '/NET_3P' 98.43 84.9)"
            move_mm "$(python3 -c "print(($ax + $bx) / 2)")" "$(python3 -c "print(($ay + $by) / 2)")"
            xdotool key "$key"; sleep 0.5
            click_mm 86 86; click_mm 90 86; click_mm 94 86
            move_mm "$cx" "$cy"
            ;;
    esac

    save_log "/work/out/$name"
    xdotool key Escape
    sleep 1
    kill $app 2> /dev/null
    wait $app 2> /dev/null

    if [ -f "$dir/pns.log" ] && [ -f "$dir/pns.dump" ] && [ -f "$dir/pns.settings" ]; then
        rm -f "$dir"/*.kicad_prl
        grep -q "\"mode\": $mode" "$dir/pns.settings" || echo "WARN $name: pns.settings has another mode than $mode"
        CURRENT_MODE=$(grep -o '"mode": [0-9]' "$dir/pns.settings" | grep -o '[0-9]$')
        printf '%s\n' "$name" >> "$OUT/tests.lst"
        echo "RECORDED $name: $(grep -c '^event' "$dir/pns.log") events"
    else
        echo "SKIP $name: no log files (the key press shows no dialog)"
    fi
}

selected=("$@")
while IFS='|' read -r name board mode op key old; do
    [ -n "$name" ] || continue
    if [ ${#selected[@]} -gt 0 ] && ! printf '%s\n' "${selected[@]}" | grep -qx "$name"; then continue; fi
    record_case "$name" "$board" "$mode" "$op" "$key" "$old"
done <<< "$CASES"

[ -f "$OUT/tests.lst" ] && python3 - "$OUT/tests.lst" << 'PY'
import sys
path = sys.argv[1]
names = [line for line in open(path).read().split("\n") if line]
open(path, "w").write("\n".join(names))
PY
echo "done: $(cat "$OUT/tests.lst" 2> /dev/null | tr '\n' ' ')"
