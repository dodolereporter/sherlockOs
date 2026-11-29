#!/usr/bin/env bash
# pacman's downloader in the Arch container (XferCommand, distro/arch/setup.sh): curl, trying a
# file again with a growing wait after a connection or server error, never after a 404 (the
# signatures pacman asks for and Arch does not publish) nor another client error (lot Q-88).
#
#   fetch.sh OUTPUT URL
set -uo pipefail

output="$1"
url="$2"
wait=10
for attempt in 1 2 3 4 5 6 7 8; do
    status="$(curl --silent --show-error --location --connect-timeout 30 --speed-limit 1024 \
        --speed-time 60 --continue-at - --output "$output" --write-out '%{http_code}' "$url")"
    code=$?
    # A complete file: curl succeeded and the server said 2xx (or 416: already complete); a local
    # repository (file://, the [sherlockos] of the images' builds) has no HTTP status at all.
    if [[ "$code" == 0 && ( "$status" =~ ^(2..|416)$ || "$url" != http* ) ]]; then
        exit 0
    fi
    # A local file that is not there (curl 37), like a 404: trying again changes nothing.
    if [[ "$code" == 37 ]]; then
        rm -f "$output"
        exit 22
    fi
    # The server answered "not there" or refused the client: trying again changes nothing.
    if [[ "$code" == 0 && "$status" =~ ^4 && ! "$status" =~ ^(408|425|429)$ ]]; then
        rm -f "$output"
        exit 22
    fi
    # Anything else (connection refused or reset, TLS, resolution, timeout, too slow, 5xx, 408,
    # 429): again, after a longer wait.
    printf 'fetch: %s: curl %s, HTTP %s, attempt %s, again in %s s\n' "$url" "$code" "${status:-none}" \
        "$attempt" "$wait" >&2
    sleep "$wait"
    wait=$((wait * 2 > 120 ? 120 : wait * 2))
done
rm -f "$output"
exit 1
