#!/usr/bin/env bash
# Refuses a change of what an installation writes outside the packages, unless it comes with a
# migration or says why none is needed (ADR 0052, docs/installer.md). Run by the workflow
# Migrations on every pull request, and by hand:
#
#   check-migrations.sh BASE HEAD     the commits of BASE..HEAD; the pull request's text in PR_BODY
#
# Passes when none of the watched paths changes; or when a migration is added to
# distro/update/migrations; or when the pull request's text, or one of its commit messages, has a
# line `no-migration: <why>`. Every migration added must be numbered after those of BASE, once,
# and executable.
set -euo pipefail
export LC_ALL=C

[[ $# -eq 2 ]] || { printf 'usage: check-migrations.sh BASE HEAD\n' >&2; exit 2; }
base="$1"
head="$2"
migrations=distro/update/migrations
name_pattern='^[0-9]{4}-[a-z0-9][a-z0-9-]*$'

# What the installer, or the image it writes (the first installation), puts on the disk outside the
# packages: the engine's steps, the disk's build and its recipe, its files and its list of packages, and the
# key's files that build.sh copies into the disk.
watched=(
    'desktop/install-engine/src/run.rs'
    'desktop/install-engine/src/steps.rs'
    'distro/disk/build.sh'
    'distro/disk/sherlockos-install-recipe'
    'distro/disk/recipe-files.sh'
    'distro/disk/packages.x86_64'
    'distro/disk/rootfs/*'
    'distro/image/profile/airootfs/*'
)

fail() {
    printf 'check-migrations: %s\n' "$*" >&2
    exit 1
}

mapfile -t changed < <(git diff --name-only "$base...$head")
touched=()
for path in "${changed[@]}"; do
    for pattern in "${watched[@]}"; do
        # shellcheck disable=SC2053 # the pattern is a glob, on purpose.
        if [[ "$path" == $pattern ]]; then
            touched+=("$path")
            break
        fi
    done
done

# The migrations added: well named, executable, after every one of BASE, each number once.
last=0000
while IFS= read -r name; do
    last="${name%%-*}"
done < <(git ls-tree --name-only "$base" "$migrations/" 2>/dev/null | sed 's|.*/||' | grep -E "$name_pattern" | sort)
added=()
while IFS=$'\t' read -r status path; do
    [[ "$status" == A* ]] || continue
    name="${path#"$migrations"/}"
    [[ "$name" != */* && "$name" != README.md ]] || continue
    [[ "$name" =~ $name_pattern ]] || fail "$path: a migration is named NNNN-name (four digits, then a-z, 0-9 and -)"
    [[ $((10#${name%%-*})) -gt $((10#$last)) ]] ||
        fail "$path: numbered $last or less, which main already has; take the next number"
    [[ "$(git ls-tree "$head" "$path" | cut -d ' ' -f 1)" == 100755 ]] ||
        fail "$path: not executable (git update-index --chmod=+x)"
    added+=("$name")
done < <(git diff --name-status --no-renames "$base...$head" -- "$migrations/")
if [[ ${#added[@]} -gt 0 ]]; then
    duplicate="$(printf '%s\n' "${added[@]}" | cut -d - -f 1 | sort | uniq -d | head -n 1)"
    [[ -z "$duplicate" ]] || fail "two migrations numbered $duplicate"
fi

if [[ ${#touched[@]} -eq 0 ]]; then
    printf 'check-migrations: nothing the installation writes changes\n'
    exit 0
fi
printf 'check-migrations: what an installation writes changes:\n'
printf '  %s\n' "${touched[@]}"
if [[ ${#added[@]} -gt 0 ]]; then
    printf 'check-migrations: with the migration(s) %s\n' "${added[*]}"
    exit 0
fi
reason="$(
    {
        printf '%s\n' "${PR_BODY:-}"
        git log --format=%B "$base..$head"
    } | tr -d '\r' | sed -n 's/^[Nn]o-migration: *\(..*\)$/\1/p' | head -n 1
)"
if [[ -n "$reason" ]]; then
    printf 'check-migrations: no migration, because: %s\n' "$reason"
    exit 0
fi
fail "installed systems would not get this change: add a migration in $migrations/ (docs/updates.md), or say why none is needed with a line « no-migration: <why> » in the pull request's text or a commit message"
