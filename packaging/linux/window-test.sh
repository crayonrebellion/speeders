#!/bin/bash
# Starts the game in a real window, starts a race with the keyboard, changes to full screen, and closes the window.
# A graphics device in software is slow, so each step waits for some seconds.
# Usage: packaging/linux/window-test.sh <program> <folder for the images>
# A computer without a screen gets one in memory.
[[ -n "${DISPLAY:-}" ]] || exec xvfb-run -s "-screen 0 1000x700x24" bash "$0" "$@"
program=$1 out=$2
export XDG_CONFIG_HOME=$(mktemp -d)
# Full screen needs a window manager.
openbox 2>/dev/null & manager=$!
trap 'kill $manager 2>/dev/null' EXIT
sleep 1
"$program" 2> >(grep -v "ALSA lib\|XDG_RUNTIME_DIR" >&2) & game=$!
fail() { echo "FAILED: $1"; import -window root "$out/window-end.png"; kill $game 2>/dev/null; exit 1; }
runs() { kill -0 $game 2>/dev/null; }
# Presses a key, and saves an image after some seconds.
step() {
    xdotool key "$1"
    sleep "$2"
    runs || fail "the game stopped too soon"
    import -window root "$out/window-$3.png"
}
for _ in $(seq 60); do
    sleep 0.5
    window=$(xdotool search --onlyvisible --name "Speeders" | tail -1)
    [[ -n "$window" ]] && break
done
[[ -n "$window" ]] || fail "there is no window"
xdotool windowactivate "$window"
started=$SECONDS
# The land behind the menu moves, so two different images show that the game draws.
images() { import -window root "$out/window-menu.png"; md5sum < "$out/window-menu.png"; }
first=$(images)
until [[ "$(images)" != "$first" ]]; do
    runs || fail "the game stopped too soon"
    (( SECONDS - started < 90 )) || fail "the game does not draw"
    sleep 1
done
echo "the menu moves after $((SECONDS - started)) seconds"
# The first press shows the biome, and the second press starts the race.
step space 15 biome
step space 25 race
cmp -s "$out/window-menu.png" "$out/window-biome.png" && fail "the game did not show the biome"
cmp -s "$out/window-biome.png" "$out/window-race.png" && fail "the race did not start"
step F11 10 full
eval "$(xdotool getwindowgeometry --shell "$window")"
echo "full screen: $WIDTH x $HEIGHT"
[[ "$WIDTH $HEIGHT" == "$(xdotool getdisplaygeometry)" ]] || fail "the window does not fill the screen"
# A busy computer can lose a key, so the test presses the keys again after 5 seconds.
for try in $(seq 6); do
    xdotool windowactivate "$window" key alt+F4
    for _ in $(seq 10); do sleep 0.5; runs || break 2; done
done
echo "the game got the keys to close $try times"
runs && fail "the game did not stop"
wait $game; code=$?
(( code == 0 )) || fail "the game stopped with the code $code"
echo "ok: the game started a race, filled the screen, and stopped"
