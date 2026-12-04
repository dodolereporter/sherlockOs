#!/usr/bin/env bash
# Tests sherlockos-charge-limit against a fake /sys and a fake state folder (lot H-10): the limit
# written into every battery that has the file and kept for the next start, 20 to 100 only, a
# machine without the file refused, `--apply` writing the kept value again without changing it.
# `just test-update`, and the `scripts` job of the CI.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
script="$here/../sherlockos-charge-limit"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT
export SHERLOCKOS_SYS="$root/sys" SHERLOCKOS_STATE="$root/state"
fail() { printf 'test-charge-limit: %s\n' "$*" >&2; exit 1; }
power="$root/sys/class/power_supply"
install -d "$power/BAT0" "$power/BAT1" "$power/AC"
printf '100\n' >"$power/BAT0/charge_control_end_threshold"
printf '100\n' >"$power/BAT1/charge_control_end_threshold"
printf '1\n' >"$power/AC/online"

sh "$script" 80
[[ "$(cat "$power/BAT0/charge_control_end_threshold")" == 80 ]] || fail "BAT0 not limited"
[[ "$(cat "$power/BAT1/charge_control_end_threshold")" == 80 ]] || fail "BAT1 not limited"
[[ ! -e "$power/AC/charge_control_end_threshold" ]] || fail "wrote in the mains"
[[ "$(cat "$root/state/charge-limit")" == 80 ]] || fail "the limit is not kept"

# The firmware forgot it: the service writes it again, and keeps what it kept.
printf '100\n' >"$power/BAT0/charge_control_end_threshold"
sh "$script" --apply
[[ "$(cat "$power/BAT0/charge_control_end_threshold")" == 80 ]] || fail "--apply did not write"
[[ "$(cat "$root/state/charge-limit")" == 80 ]] || fail "--apply changed the kept value"

# Out of range, not a number, nothing: refused, nothing changed.
for bad in 19 101 "" abc 8x -5 "80 90"; do
    if sh "$script" "$bad" 2>/dev/null; then fail "'$bad' accepted"; fi
done
sh "$script" 20
sh "$script" 100
[[ "$(cat "$root/state/charge-limit")" == 100 ]] || fail "the edges are not kept"
[[ "$(cat "$power/BAT1/charge_control_end_threshold")" == 100 ]] || fail "100 not written"

# No kept value: --apply does nothing. A machine without the file: status 1, nothing kept.
rm -rf "$root/state"
sh "$script" --apply || fail "--apply without a kept value failed"
rm "$power"/BAT*/charge_control_end_threshold
if sh "$script" 80 2>/dev/null; then fail "a machine without the file accepted a limit"; fi
[[ ! -e "$root/state/charge-limit" ]] || fail "kept a limit nobody has"
printf 'test-charge-limit: passed\n'
