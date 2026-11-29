#!/usr/bin/env bash
# The version of SherlockOS (ADR 0046), sourced by the build scripts and by
# distro/tests/versions.sh. The version lives in the VERSION file at the root of the repository:
# YEAR.MAJOR.MINOR, with -beta.N for the betas of a major after the first.

# version_check VERSION: succeeds if VERSION is YEAR.MAJOR.MINOR[-beta.N].
version_check() {
    [[ "$1" =~ ^20[0-9]{2}\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-beta\.[1-9][0-9]*)?$ ]]
}

# version_pacman VERSION: the same version as pacman orders it: 2027.2.0-beta.1 -> 2027.2.0beta1,
# before 2027.2.0.
version_pacman() {
    local version="$1"
    printf '%s\n' "${version/-beta./beta}"
}

# version_id VERSION: YEAR.MAJOR, for VERSION_ID of os-release.
version_id() {
    local version="${1%%-*}"
    printf '%s\n' "${version%.*}"
}

# version_codename VERSION CODENAMES: the shown name and the identifier of its major, from the
# codenames file, separated by a tab; nothing for a major without one.
version_codename() {
    local major
    major="$(printf '%s\n' "$1" | cut -d. -f2)"
    awk -v major="$major" '$1 == major { id = $NF; $1 = ""; $NF = ""; sub(/^ +/, ""); sub(/ +$/, "");
        printf "%s\t%s\n", $0, id }' "$2"
}

# version_build REPO: the version of the packages built from the commit checked out in REPO:
# the version of VERSION for the commit tagged v<VERSION>, <version>.r<commits>.g<commit> for any
# other, always growing (the CI checks out the whole history).
version_build() {
    local repo="$1" version git
    version="$(<"$repo/VERSION")"
    version_check "$version" || return 1
    git=(git -c safe.directory="$repo" -C "$repo")
    if "${git[@]}" tag --points-at HEAD | grep -qxF "v$version"; then
        version_pacman "$version"
    else
        printf '%s.r%s.g%s\n' "$(version_pacman "$version")" \
            "$("${git[@]}" rev-list --count HEAD)" "$("${git[@]}" rev-parse --short=10 HEAD)"
    fi
}
