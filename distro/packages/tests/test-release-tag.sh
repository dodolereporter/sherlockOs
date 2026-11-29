#!/usr/bin/env bash
# Tests the tags, titles and headings of release.sh (docs/releases.md): `just test-release`, and
# the `scripts` job of the CI. Only bash: no network, no key, no container.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=distro/packages/release.sh
. "$here/../release.sh"

failures=0
expect() {
    if [[ "$2" == "$3" ]]; then
        printf 'ok    %s\n' "$1"
    else
        printf 'FAIL  %s: "%s", expected "%s"\n' "$1" "$2" "$3"
        failures=$((failures + 1))
    fi
}
# tag VERSION KIND TAG...: the tag release_tag gives with these tags, or "refused".
tag() {
    local version="$1" kind="$2"
    shift 2
    printf '%s\n' "$@" | release_tag "$version" "$kind" 2>/dev/null || echo refused
}

expect "the first beta" "$(tag 2027.0.0 beta)" v2027.0.0-beta.1
expect "the first beta, beside the repository's releases" \
    "$(tag 2027.0.0 beta repo-2026.11.29-1 repo-current)" v2027.0.0-beta.1
expect "the next beta" "$(tag 2027.0.0 beta v2027.0.0-beta.1 v2027.0.0-beta.2)" v2027.0.0-beta.3
expect "the beta after the ninth, by number" \
    "$(tag 2027.0.0 beta v2027.0.0-beta.9 v2027.0.0-beta.10 v2027.0.0-beta.2)" v2027.0.0-beta.11
expect "the betas of another version do not count" \
    "$(tag 2027.0.1 beta v2027.0.0-beta.4 v2027.0.0 v2027.0.10-beta.2)" v2027.0.1-beta.1
expect "the first release candidate, after the betas" \
    "$(tag 2027.0.0 rc v2027.0.0-beta.1 v2027.0.0-beta.2)" v2027.0.0-rc.1
expect "the next release candidate" "$(tag 2027.0.0 rc v2027.0.0-beta.2 v2027.0.0-rc.1)" v2027.0.0-rc.2
expect "no beta after a release candidate" "$(tag 2027.0.0 beta v2027.0.0-rc.1)" refused
expect "the version itself" "$(tag 2027.0.0 final v2027.0.0-beta.3 v2027.0.0-rc.2)" v2027.0.0
expect "the version itself, without a beta before" "$(tag 2027.0.0 final)" v2027.0.0
expect "a version released already is refused" "$(tag 2027.0.0 final v2027.0.0-rc.1 v2027.0.0)" refused
expect "and so is a beta of it" "$(tag 2027.0.0 beta v2027.0.0)" refused
expect "an unknown kind is refused" "$(tag 2027.0.0 alpha)" refused
expect "a VERSION with a suffix is refused" "$(tag 2027.2.0-beta.1 beta)" refused

# check-language: allow-next-line
expect "the title of a beta" "$(release_title v2027.0.0-beta.1 Lisbon)" "SherlockOS 2027.0.0 Lisbon — bêta 1"
expect "the title of a release candidate" "$(release_title v2027.0.0-rc.2 Lisbon)" "SherlockOS 2027.0.0 Lisbon — RC 2"
expect "the title of the version" "$(release_title v2027.0.0 Lisbon)" "SherlockOS 2027.0.0 Lisbon"
expect "the title of a major without a codename" "$(release_title v2040.99.0 "")" "SherlockOS 2040.99.0"

expect "a desktop lot" "$(release_group "D-36: global menu in the bar (#96, #97)")" Bureau
expect "two lots of Evidence" "$(release_group "E-01a, E-01b: multiple selection (#66, #69)")" Evidence
expect "a lot of the installer" "$(release_group "S-21b: the key installs SherlockOS (#568)")" Installateur
expect "a lot of the system" "$(release_group "S-19d: the index carries the date (#521)")" Distribution
# check-language: allow-next-line
expect "a lot of the CI" "$(release_group "Q-94: heavy CI jobs (#631)")" "CI et qualité"
expect "anything else" "$(release_group "J3C: the lock, as tried on the laptop (#247)")" Divers

printf 'release tags: %s failure(s)\n' "$failures"
((failures == 0))
