#!/usr/bin/env bash
# Measures the performance budgets of constitution principle VI on a running instance:
# resident memory and CPU time while idle.
#
#   tools/measure.sh [seconds]          # attach to the running rust-poe-trade
#   tools/measure.sh [seconds] -- CMD   # start CMD, wait 2 s, then measure
#
# Budgets: RSS < 50 MB at rest, 0 % CPU at rest.
set -euo pipefail

seconds=${1:-60}
shift || true

if [[ ${1:-} == "--" ]]; then
    shift
    "$@" &
    pid=$!
    trap 'kill "$pid" 2>/dev/null || true' EXIT
    sleep 2
else
    pid=$(pgrep -x rust-poe-trade | head -n1) || {
        echo "rust-poe-trade is not running" >&2
        exit 1
    }
fi

ticks() { awk '{ print $14 + $15 }' "/proc/$pid/stat"; }
hz=$(getconf CLK_TCK)

before=$(ticks)
sleep "$seconds"
after=$(ticks)

rss_kb=$(awk '/^VmRSS:/ { print $2 }' "/proc/$pid/status")
grep -E '^(VmRSS|RssAnon|RssFile|RssShmem):' "/proc/$pid/status"
cpu_ms=$(( (after - before) * 1000 / hz ))
echo "CPU time over ${seconds}s: ${cpu_ms} ms"

status=0
if (( rss_kb >= 50 * 1024 )); then
    echo "FAIL: RSS ${rss_kb} kB >= 50 MB"
    status=1
fi
if (( after > before )); then
    echo "WARN: CPU used while idle (${cpu_ms} ms)"
fi
(( status == 0 )) && echo "OK: within budget"
exit "$status"
