#!/usr/bin/env bash
# Tests of the version numbers (ADR 0046): the forms of distro/packages/version.sh, and the order
# pacman gives them, with vercmp. Runs where pacman is (the Arch container): distro/packages/build.sh
# runs it before building. Code 0 if every case passes.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=distro/packages/version.sh
. "$here/../packages/version.sh"
codenames="$here/../packages/sherlockos/release/codenames"

failures=0
check() {
    if [[ "$2" == "$3" ]]; then
        printf 'ok      %s\n' "$1"
    else
        printf 'FAILED  %s: "%s", expected "%s"\n' "$1" "$2" "$3"
        failures=$((failures + 1))
    fi
}

for good in 2027.0.0 2027.0.1 2027.1.0 2027.1.12 2028.2.0-beta.1 2028.2.0-beta.10; do
    check "valid $good" "$(version_check "$good" && echo yes || echo no)" yes
done
for bad in 0.0.0 2027.0 2027.01.0 2027.0.0-rc.1 2027.0.0-beta.0 2027.0.0beta1 "2027.0.0 "; do
    check "refused \"$bad\"" "$(version_check "$bad" && echo yes || echo no)" no
done

check "pacman form of a release" "$(version_pacman 2027.1.0)" 2027.1.0
check "pacman form of a beta" "$(version_pacman 2027.2.0-beta.1)" 2027.2.0beta1
check "VERSION_ID of a beta of 2027" "$(version_id 2027.0.1)" 2027.0
check "VERSION_ID of a later beta" "$(version_id 2028.2.0-beta.3)" 2028.2
check "codename of 2027.0" "$(version_codename 2027.0.1 "$codenames")" $'Lisbon\tlisbon'
check "codename of 2027.1" "$(version_codename 2027.1.4 "$codenames")" $'Lisbon\tlisbon'
check "codename in two words" "$(version_codename 2030.4.0 "$codenames")" $'Van Pelt\tvanpelt'
check "no codename yet" "$(version_codename 2040.99.0 "$codenames")" ""

# Each version is older than the next one, for pacman.
order=(
    2027.0.0.r12.g0123abcdef 2027.0.1 2027.0.1.r3.g0123abcdef 2027.0.2 2027.1.0 2027.1.1
    2027.1.1.r5.g0123abcdef 2028.2.0beta1 2028.2.0beta1.r2.g0123abcdef 2028.2.0beta2
    2028.2.0beta10 2028.2.0 2028.2.1
)
for ((i = 0; i + 1 < ${#order[@]}; i++)); do
    check "${order[i]} before ${order[i + 1]}" "$(vercmp "${order[i]}" "${order[i + 1]}")" -1
done

printf 'versions: %s failure(s)\n' "$failures"
((failures == 0))
