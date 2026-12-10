#!/usr/bin/env bash
# Saves every item text copied in game (Ctrl + C on an item) into tests/fixtures/items/,
# for the golden tests (tasks T013/T014). Stop with Ctrl + C in this terminal.
set -euo pipefail

# terminals started outside the session (tmux, ssh…) may lack the Wayland variables
export XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-/run/user/$(id -u)}
if [[ -z ${WAYLAND_DISPLAY:-} ]]; then
    socket=$(find "$XDG_RUNTIME_DIR" -maxdepth 1 -type s -name 'wayland-[0-9]*' | sort | head -n1)
    [[ -n $socket ]] || { echo "no Wayland session found in $XDG_RUNTIME_DIR" >&2; exit 1; }
    export WAYLAND_DISPLAY=${socket##*/}
fi

dir="$(cd "$(dirname "$0")/.." && pwd)/tests/fixtures/items"
mkdir -p "$dir"
echo "Saving copied items to $dir (Ctrl + C here to stop)"

save() {
    tmp=$(mktemp)
    trap 'rm -f "$tmp"' RETURN
    cat > "$tmp" # byte for byte, as the game copied it
    [[ $(head -c 11 "$tmp") == "Item Class:" ]] || return 0
    # the name follows the "Rarity:" line (Viscera have none: second line); make it a file name
    name=$(awk 'NR == 2 && !/^Rarity:/ { print; exit } NR == 3 { print; exit }' "$tmp" | tr -d '\r' | tr '[:upper:]' '[:lower:]' \
        | sed -E 's/[^a-z0-9]+/-/g; s/^-|-$//g')
    file="$dir/${name:-item}.txt"
    n=2
    while [[ -e $file ]]; do
        cmp -s "$file" "$tmp" && { echo "already saved: $(basename "$file")"; return 0; }
        file="$dir/${name:-item}-$n.txt"
        n=$((n + 1))
    done
    cp "$tmp" "$file"
    echo "saved $(basename "$file") ($(ls "$dir" | wc -l) items)"
}
export -f save
export dir
exec wl-paste --no-newline --type text --watch bash -c save
