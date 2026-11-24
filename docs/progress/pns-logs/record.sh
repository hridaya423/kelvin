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
end_drag_walkaround1|VIA|2|drag|d|via_drag_walkaround1
route_walkaround1|SHOVE|2|route|x|simple_shove1
route_mark1|SHOVE|0|route|x|simple_shove1
end_drag_shove1|VIA|1|drag|d|via_drag_walkaround1
shove_p01|SHOVE|1|route|x|simple_shove1
shove_p02|SHOVE|1|route|x|simple_shove1
shove_p03|SHOVE|1|route|x|simple_shove1
shove_p04|SHOVE|1|route|x|simple_shove1
shove_p05|SHOVE|1|route|x|simple_shove1
shove_p06|SHOVE|1|route|x|simple_shove1
shove_p07|SHOVE|1|route|x|simple_shove1
shove_p08|SHOVE|1|route|x|simple_shove1
shove_p09|SHOVE|1|route|x|simple_shove1
shove_p10|SHOVE|1|route|x|simple_shove1
shove_p11|SHOVE|1|route|x|simple_shove1
shove_p12|SHOVE|1|route|x|simple_shove1
shove_p13|SHOVE|1|route|x|simple_shove1
shove_p14|SHOVE|1|route|x|simple_shove1
shove_p15|SHOVE|1|route|x|simple_shove1
shove_p16|SHOVE|1|route|x|simple_shove1
shove_p17|SHOVE|1|route|x|simple_shove1
shove_p18|SHOVE|1|route|x|simple_shove1
shove_p19|SHOVE|1|route|x|simple_shove1
shove_p20|SHOVE|1|route|x|simple_shove1
shove_p21|SHOVE|1|route|x|simple_shove1
shove_p22|SHOVE|1|route|x|simple_shove1
shove_p23|SHOVE|1|route|x|simple_shove1
shove_p24|SHOVE|1|route|x|simple_shove1
shove_p25|SHOVE|1|route|x|simple_shove1
diffpair_shove1|SKEW|1|diffpair|6|-
diffpair_diagonal1|DIAG|1|diagonal|6|-
diffpair_offdiagonal1|DIAG2|1|diagonalbeside|6|-
diffpair_walkaround1|SKEW|2|diffpair|6|-
multidrag1|DRAG|1|multidrag|d|simple_drag_shove1
'

mkdir -p "$OUT"
rm -f "$OUT/tests.lst"

fresh_home() {
    local mode=$1 old=$2
    pkill -f pcbnew 2> /dev/null
    sleep 2
    export HOME=$(mktemp -d /tmp/home-XXXXXX)
    mkdir -p "$HOME/.config/kicad/10.0"
    echo 'EnableRouterDump=1' > "$HOME/.config/kicad/10.0/kicad_advanced"
    python3 - "$mode" "$WORK/old/$old.settings" "$HOME/.config/kicad/10.0/pcbnew.json" << 'PY'
import json, os, sys
mode, source, target = int(sys.argv[1]), sys.argv[2], sys.argv[3]
settings = json.load(open(source)) if os.path.exists(source) else {"meta": {"version": 0}}
settings["mode"] = mode
settings.setdefault("via_force_prop_iteration_limit", 40)
json.dump({"meta": {"version": 5}, "editing": {"magnetic_pads": 2}, "tools": {"pns": settings}}, open(target, "w"), indent=2)
PY
}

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
text = re.sub(r"\n\t\((?:segment|via)\n.*?\n\t\)", "", text, flags=re.S)
open(sys.argv[2], "w", encoding="utf-8").write(text)
PY
}

# Pixel mapping. The window is fixed (no window manager, one size), so "zoom to fit" (Home) gives one
# mapping per board. Two probe points are read from the status bar with OCR.
calibrate() {
    local readings=""
    for p in "$@"; do
        local x=${p%,*} y=${p#*,} xy="" try
        for try in 1 2 3 4; do
            xdotool mousemove $((x + try)) $((y + try))
            sleep 1
            xdotool mousemove "$x" "$y"
            sleep 1
            import -window root "$WORK/shot.png"
            convert "$WORK/shot.png" -crop 200x22+690+1058 +repage -resize 500% -colorspace Gray -normalize "$WORK/status.png"
            local text
            text=$(tesseract "$WORK/status.png" - --psm 7 -c tessedit_char_whitelist='XY0123456789.- ' 2> /dev/null | tr -d '\n')
            echo "CAL $p try $try '$text'" >> "$WORK/ocr.log"
            xy=$(echo "$text" | grep -o 'X *-\?[0-9]*\.[0-9]*  *Y *-\?[0-9]*\.[0-9]*' | head -1 | tr -dc '0-9. -' | xargs)
            [ -n "$xy" ] && break
        done
        [ -n "$xy" ] || return 1
        readings="$readings $p,$(echo "$xy" | tr ' ' ',')"
    done
    python3 - $readings << 'PY' > "$WORK/map.txt" || return 1
import sys
(px1, py1, bx1, by1), (px2, py2, bx2, by2) = [[float(v) for v in a.split(",")] for a in sys.argv[1:3]]
if bx1 == bx2 or by1 == by2:
    sys.exit(1)
sx, sy = (px2 - px1) / (bx2 - bx1), (py2 - py1) / (by2 - by1)
print(sx, px1 - bx1 * sx, sy, py1 - by1 * sy)
PY
}

to_pixel() {
    read -r sx ox sy oy < "$WORK/map.txt"
    python3 -c "print(round($sx * $1 + $ox), round($sy * $2 + $oy))"
}

case_view() {
    local op=$1 old=$2 file=$3
    case $op in
        diffpair)
            local pad_x pad_y
            read -r pad_x pad_y <<< "$(pad_of_net "$file" '/NET_3P' 74.97 84.86)"
            echo "$pad_x $pad_y 30 $pad_x $pad_y"
            ;;
        diagonal | diagonalbeside) echo "10 10 22 20 20" ;;
        multidrag) echo "129.825 21.255 40 129.825 21.255" ;;
        *)
            python3 - "$WORK/old/$old.log" << 'PY'
import sys
points = []
start = None
for line in open(sys.argv[1]):
    f = line.split()
    if f and f[0] == "event":
        x, y = int(f[1]) / 1e6, int(f[2]) / 1e6
        if f[3] in ("0", "1") and start is None:
            start = (x, y)
        if f[3] in ("0", "1", "2", "3"):
            points.append((x, y))
width = max(p[0] for p in points) - min(p[0] for p in points)
height = max(p[1] for p in points) - min(p[1] for p in points)
print(start[0], start[1], min(1000 / (width + 8), 650 / (height + 8), 60), (max(p[0] for p in points) + min(p[0] for p in points)) / 2, (max(p[1] for p in points) + min(p[1] for p in points)) / 2)
PY
            ;;
    esac
}

clamp() { python3 -c "print(min(max(int($1), $2), $3))"; }

center_on() {
    local px py
    read -r px py <<< "$(to_pixel "$1" "$2")"
    xdotool mousemove "$px" "$py"
    sleep 0.5
    xdotool key F4
    sleep 2
    calibrate 800,450 1200,700
}

zoom_to() {
    local sx=$1 sy=$2 want=$3 step
    for step in $(seq 1 14); do
        local scale
        read -r scale _ < "$WORK/map.txt"
        [ "$(python3 -c "print(1 if $scale >= $want else 0)")" = 1 ] && return 0
        local px py
        read -r px py <<< "$(to_pixel "$sx" "$sy")"
        xdotool mousemove "$px" "$py"
        sleep 0.5
        xdotool click 4
        sleep 1.5
        calibrate "$(clamp "$px - 250" 400 1560),$(clamp "$py - 150" 220 940)" "$(clamp "$px + 250" 440 1600),$(clamp "$py + 150" 260 980)" || return 1
    done
    return 1
}

move_mm() { xdotool mousemove $(to_pixel "$1" "$2"); sleep "${MOVE_SLEEP:-0.15}"; }

click_mm() { move_mm "$1" "$2"; xdotool click 1; sleep 0.3; }

save_log() {
    local dir=$1 name=$2
    import -window root "$WORK/before-save-$name.png"
    python3 - "$WORK/map.txt" "$dir/pns.view" << 'PY'
import sys
sx, ox, sy, oy = [float(v) for v in open(sys.argv[1]).read().split()]
left, top, right, bottom = 340, 132, 1641, 1022
open(sys.argv[2], "w").write("%d %d %d %d\n" % (round((left - ox) / sx * 1e6), round((top - oy) / sy * 1e6), round((right - ox) / sx * 1e6), round((bottom - oy) / sy * 1e6)))
PY
    xdotool key 0
    sleep 2
    xdotool type --delay 40 "$dir/pns"
    sleep 1
    xdotool key Return
    sleep 3
}

waypoints() {
    python3 - "$1" "$2" << 'PY'
import os, sys
step = int(sys.argv[2])
moves = 0
last_fix = None
for line in open(sys.argv[1]):
    f = line.split()
    if not f or f[0] != "event":
        continue
    kind = f[3]
    if kind == "2" and (f[1], f[2]) == last_fix:
        continue
    if kind in ("0", "1", "2"):
        print(kind, int(f[1]) / 1e6, int(f[2]) / 1e6)
        if kind == "2":
            last_fix = (f[1], f[2])
    elif kind in ("6",):
        print("6 0 0")
    elif kind == "3":
        moves += 1
        if moves > int(os.environ.get("MOVE_LIMIT", "100000")):
            break
        if moves % step == 0:
            print("3", int(f[1]) / 1e6, int(f[2]) / 1e6)
PY
}

record_case() {
    local name=$1 board=$2 mode=$3 op=$4 key=$5 old=$6
    export MOVE_LIMIT=100000
    MOVE_SLEEP=0.15
    [ "$op" = route ] && MOVE_SLEEP=1.2
    [[ $name =~ _p([0-9]+)$ ]] && MOVE_LIMIT=${BASH_REMATCH[1]}
    local dir=$OUT/$name
    mkdir -p "$dir"
    local file=$WORK/board-$name.kicad_pcb
    if [ "$board" = SKEW ]; then
        make_skew_board "$WORK/src/SKEW.kicad_pcb" "$file"
    else
        cp "$WORK/src/$board.kicad_pcb" "$file"
    fi
    cp "$WORK/src/$board.kicad_pro" "$WORK/board-$name.kicad_pro"

    rm -f "$WORK"/~*.lck "$WORK"/*.lck
    fresh_home "$mode" "$old"
    pcbnew "$file" > "$WORK/pcbnew-$name.log" 2>&1 &
    local app=$!
    local waited=0 wizard="" editor=""
    while [ $waited -lt 90 ]; do
        wizard=$(xdotool search --onlyvisible --name "KiCad Setup" | head -1)
        [ -n "$wizard" ] && break
        sleep 2
        waited=$((waited + 2))
    done
    if [ -n "$wizard" ]; then
        sleep 3
        xdotool windowfocus "$wizard"
        xdotool key Escape
        sleep 2
        xdotool key Return
    fi
    waited=0
    while [ $waited -lt 90 ]; do
        editor=$(xdotool search --onlyvisible --name "board-$name" | head -1)
        [ -n "$editor" ] && break
        sleep 2
        waited=$((waited + 2))
    done
    echo "WINDOWS $name: wizard=$wizard editor=$editor waited=$waited" >> "$WORK/ocr.log"
    if [ -z "$editor" ]; then
        for w in $(xdotool search --onlyvisible --name ""); do echo "  window $w '$(xdotool getwindowname "$w")'" >> "$WORK/ocr.log"; done
        import -window root "$WORK/no-editor-$name.png"
        echo "SKIP $name: the editor shows no board"
        kill $app
        wait $app 2> /dev/null
        return
    fi
    sleep 6
    xdotool windowmove "$editor" 0 0
    xdotool windowsize "$editor" "$SCREEN_W" "$SCREEN_H"
    sleep 4
    xdotool mousemove 960 540 click 1
    sleep 1
    xdotool key Escape
    xdotool key Home
    sleep 3
    calibrate 400,300 1400,800 || { echo "SKIP $name: calibration"; kill $app; wait $app 2> /dev/null; return; }
    local start_x start_y want centre_x centre_y
    read -r start_x start_y want centre_x centre_y <<< "$(case_view "$op" "$old" "$file")"
    center_on "$centre_x" "$centre_y" || { echo "SKIP $name: centre"; kill $app; wait $app 2> /dev/null; return; }
    zoom_to "$centre_x" "$centre_y" "$want" || { echo "SKIP $name: zoom"; kill $app; wait $app 2> /dev/null; return; }
    echo "VIEW $name: start $start_x $start_y scale $(cut -d' ' -f1 "$WORK/map.txt")" >> "$WORK/ocr.log"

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
            done < <(waypoints "$WORK/old/$old.log" 1)
            ;;
        drag)
            while read -r kind x y; do
                case $kind in
                    1) move_mm "$x" "$y"; xdotool key "$key"; sleep 0.5 ;;
                    3) move_mm "$x" "$y" ;;
                esac
            done < <(waypoints "$WORK/old/$old.log" 1)
            ;;
        multidrag)
            move_mm 125 18; xdotool mousedown 1; move_mm 133 30; xdotool mouseup 1; sleep 0.5
            move_mm 129.825 21.255; xdotool key "$key"; sleep 0.5
            for step in $(seq 1 20); do move_mm "$(python3 -c "print(129.825 + 0.2 * $step)")" 21.255; done
            ;;
        diagonal | diagonalbeside)
            local end_y=30
            [ "$op" = diagonalbeside ] && end_y=29
            move_mm 10 9.4
            xdotool key "$key"; sleep 0.5
            for step in 1 2 3 4 5 6 7 8 9; do move_mm "$(python3 -c "print(10 + 2 * $step)")" "$(python3 -c "print(10 + 2 * $step)")"; done
            move_mm 30 "$end_y"
            sleep 2
            import -window root "$WORK/head-$name.png"
            ;;
        diffpair)
            read -r ax ay <<< "$(pad_of_net "$file" '/NET_3P' 74.97 84.86)"
            read -r cx cy <<< "$(pad_of_net "$file" '/NET_3P' 98.43 84.9)"
            move_mm "$ax" "$ay"
            xdotool key "$key"; sleep 0.5
            local middle
            middle=$(python3 -c "print(($ax + $cx) / 2)")
            move_mm "$middle" "$ay"
            click_mm "$middle" "$ay"
            move_mm "$cx" "$cy"
            ;;
    esac

    save_log "/work/out/$name" "$name"
    xdotool key Escape
    sleep 1
    kill $app 2> /dev/null
    wait $app 2> /dev/null

    if [ -f "$dir/pns.log" ] && [ -f "$dir/pns.dump" ] && [ -f "$dir/pns.settings" ]; then
        rm -f "$dir"/*.kicad_prl
        grep -q "\"mode\": $mode" "$dir/pns.settings" || echo "WARN $name: pns.settings has another mode than $mode"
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
