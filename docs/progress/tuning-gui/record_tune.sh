#!/bin/bash
# Rebuild the tuning patterns of boards with pcbnew 10.0.8 (Edit > Update All Tuning Patterns), then save.
export DISPLAY=:99
WORK=/work
mkdir -p $WORK/out $WORK/shots
Xvfb :99 -screen 0 1920x1080x24 > $WORK/xvfb.log 2>&1 &
sleep 2

ticks() {
    local pid
    for pid in $(pgrep pcbnew); do awk '{print $14 + $15}' /proc/$pid/stat 2> /dev/null; done | sort -n | tail -1
}

cpu_idle() {
    local calm=0 waited=0 a b
    while [ $waited -lt ${1:-1800} ]; do
        a=$(ticks); sleep 5; b=$(ticks); waited=$((waited + 5))
        if [ $((b - a)) -lt 25 ]; then calm=$((calm + 1)); else calm=0; fi
        [ $calm -ge 4 ] && return 0
    done
    return 1
}

idle() {
    local min=$1 same=0 last="" cur waited=0
    while [ $waited -lt ${2:-900} ]; do
        sleep 4; waited=$((waited + 4))
        cur=$(import -window root -resize 25% gray:- | md5sum | cut -c1-16)
        if [ "$cur" = "$last" ]; then same=$((same + 1)); else same=0; fi
        last=$cur
        [ $same -ge $min ] && return 0
    done
    return 1
}

one() {
    local name=$1 board=$2
    pkill -f pcbnew 2> /dev/null
    sleep 2
    export HOME=$(mktemp -d /tmp/home-XXXXXX)
    mkdir -p $HOME/.config/kicad/10.0
    rm -rf /tmp/b-$name
    cp -r $WORK/src/$name /tmp/b-$name
    cd /tmp/b-$name
    local t0=$(date +%s)
    pcbnew /tmp/b-$name/$board.kicad_pcb > $WORK/pcbnew-$name.log 2>&1 &
    local app=$!
    local w=0 wiz="" ed=""
    while [ $w -lt 120 ]; do
        wiz=$(xdotool search --onlyvisible --name "KiCad Setup" | head -1)
        [ -n "$wiz" ] && break
        sleep 2; w=$((w + 2))
    done
    if [ -n "$wiz" ]; then sleep 3; xdotool windowfocus $wiz; xdotool key Escape; sleep 2; xdotool key Return; fi
    w=0
    while [ $w -lt 300 ]; do
        ed=$(xdotool search --onlyvisible --name "$board" | head -1)
        [ -n "$ed" ] && break
        sleep 2; w=$((w + 2))
    done
    if [ -z "$ed" ]; then echo "SKIP $name: no editor window"; kill $app; return; fi
    xdotool windowmove $ed 0 0; xdotool windowsize $ed 1920 1080
    idle 4 1500 || echo "WARN $name: load not idle"
    import -window root $WORK/shots/$name-1-loaded.png
    xdotool key alt+e
    sleep 2
    xdotool mousemove 155 467
    sleep 1
    xdotool click 1
    sleep 5
    local menu=$(import -window root -crop 1x1+200+250 txt:- | tail -1 | grep -c "FFFFFF\|F[0-9A-F]F[0-9A-F]F[0-9A-F]")
    if [ "$menu" != "0" ]; then
        echo "NOTE $name: the menu is still open, pressing Return"
        xdotool key Return
        sleep 3
    fi
    cpu_idle 3000 || echo "WARN $name: update cpu not idle"
    import -window root $WORK/shots/$name-2-updated.png
    local before=$(stat -c %Y /tmp/b-$name/$board.kicad_pcb)
    xdotool key ctrl+s
    sleep 4
    cpu_idle 1200 || echo "WARN $name: save cpu not idle"
    import -window root $WORK/shots/$name-3-saved.png
    local after=$(stat -c %Y /tmp/b-$name/$board.kicad_pcb)
    if [ "$before" != "$after" ]; then
        cp /tmp/b-$name/$board.kicad_pcb $WORK/out/$name.kicad_pcb
        echo "DONE $name: $(( $(date +%s) - t0 )) s, saved"
    else
        echo "FAIL $name: the file did not change"
    fi
    xdotool key Escape
    kill $app 2> /dev/null
    wait $app 2> /dev/null
}

while IFS='|' read -r name board; do
    [ -n "$name" ] || continue
    if [ $# -gt 0 ] && ! printf '%s\n' "$@" | grep -qx "$name"; then continue; fi
    one "$name" "$board"
done < $WORK/list.txt
