#!/usr/bin/env bash
# Observe the socket families used by these local offscreen replays on Linux.
set -euo pipefail

if [[ $# != 4 ]]; then
    printf 'Usage: %s DEMO LOCAL_DATA CACHE_ROOT OUTPUT\n' "$0" >&2
    exit 64
fi
if ! command -v strace >/dev/null; then
    printf 'strace is required to observe socket activity.\n' >&2
    exit 69
fi

demo=$1
data=$2
cache=$3
output=$4
mkdir -p "$output"
view=(--focus dateline)
if [[ ${MERCATIA_OFFLINE_VIEW:-dateline} == global ]]; then
    view=(--scenario B --at-ms 7250)
fi

manifest_before=$(sha256sum "$data/manifest.json")
failed=0
for mode in geometry textures hybrid; do
    strace -f -e trace=network -o "$output/$mode.network.log" \
        "$demo" snapshot --data "$data" --cache "$cache/$mode" \
        --output "$output/$mode.png" "${view[@]}" --render-mode "$mode" || failed=1
done
manifest_after=$(sha256sum "$data/manifest.json")
[[ "$manifest_before" == "$manifest_after" ]]
if (( failed )); then
    printf 'At least one replay failed. Socket validation is incomplete.\n' >&2
    exit "$failed"
fi

if grep -nE 'socket\(AF_INET6?[),]' "$output/"*.network.log; then
    printf 'Observed IPv4 or IPv6 socket activity.\n' >&2
    exit 2
fi
printf 'No IPv4 or IPv6 sockets were observed in the recorded replays.\n'
