#!/usr/bin/env bash
# Saves every item text copied in game (Ctrl + C on an item) into tests/fixtures/items/,
# for the golden tests (tasks T013/T014). Stop with Ctrl + C in this terminal.
set -euo pipefail

dir="$(cd "$(dirname "$0")/.." && pwd)/tests/fixtures/items"
mkdir -p "$dir"
echo "Saving copied items to $dir (Ctrl + C here to stop)"

save() {
    tmp=$(mktemp)
    trap 'rm -f "$tmp"' RETURN
    cat > "$tmp" # byte for byte, as the game copied it
    [[ $(head -c 11 "$tmp") == "Item Class:" ]] || return 0
    # third line is the item name; turn it into a file name
    name=$(sed -n 3p "$tmp" | tr -d '\r' | tr '[:upper:]' '[:lower:]' \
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
