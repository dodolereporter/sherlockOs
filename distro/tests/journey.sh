#!/usr/bin/env bash
# The user's journey (lot Q-110, docs/user-journey.md): boots the disk test-install made, with
# distro/tests/journey/guest-journey.sh given to its boot marker, then checks that the login screen
# showed its time and its form before any input. Runs in the build container, as boot.sh.
#
#   journey.sh [disk]      distro/tests/output/install/disk.qcow2 by default
#
# Environment variables: BOOT_MEMORY (3072 by default) and BOOT_TIMEOUT (1200) as for boot.sh, and
#   JOURNEY_OUTPUT   folder of the serial log and the screenshots, distro/tests/output/install/journey
set -uo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
disk="${1:-$here/output/install/disk.qcow2}"
output="${JOURNEY_OUTPUT:-$here/output/install/journey}"
[[ -f "$disk" ]] || { printf 'journey: %s not found, run just test-install first\n' "$disk" >&2; exit 2; }
python3 -I "$here/journey/visible.py" --self-test >/dev/null || { printf 'journey: visible.py fails its self-test\n' >&2; exit 2; }
mkdir -p "$output"
rm -f "$output"/*.png

code=0
BOOT_MEMORY="${BOOT_MEMORY:-3072}" BOOT_TIMEOUT="${BOOT_TIMEOUT:-1200}" BOOT_OUTPUT="$output" \
    BOOT_FW_CFG_SCRIPT="$here/journey/guest-journey.sh" BOOT_FAIL_MARKER="sherlockos: no BOOT-OK" \
    "$here/boot.sh" "$disk" || code=1

# The login screen 3 s in and when the journey starts, both before any input, against its screen
# after a key: the greeter's entrance must not stop before its elements show.
printf 'journey: the login screen before any input\n'
if ! python3 -I "$here/journey/visible.py" "$output/journey-login-key.png" \
    "$output/greeter-3s.png" "$output/journey-login.png"; then
    printf 'journey: FAILED, the login screen did not show its time and its form before any input\n'
    code=1
fi
exit "$code"
