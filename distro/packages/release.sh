#!/usr/bin/env bash
# Cuts a release of SherlockOS from a commit of main: a beta, a release candidate or the version
# itself, tagged v<VERSION>-beta.<n>, v<VERSION>-rc.<n> or v<VERSION> (ADR 0046). It publishes the
# ISO that the workflow CI distro built and booted for that commit, never a new build, with its
# SHA256SUMS signed by the project's key. Run by hand through the workflow Release: see
# docs/releases.md. These releases are never removed; publish.sh only removes repo-* releases.
#
#   release.sh beta | rc | final
#
# Environment variables:
#   GITHUB_REPOSITORY      owner/name of the repository (set by the CI)
#   GH_TOKEN               the token gh uses: contents: write for the release, actions: read for
#                          the runs of CI distro and their artifacts
#   RELEASE_COMMIT         the commit released, on main (GITHUB_SHA in the workflow)
#   PACMAN_SIGNING_KEY     the signing subkey, armored, as for the repository (docs/publishing.md)
#   PACMAN_SIGNING_KEY_ID  its fingerprint, 40 hexadecimal digits
#   RELEASE_DRY_RUN        1: checks and prepares everything, prints the notes, publishes nothing
#   RELEASE_WORK           where the ISO is downloaded and cut, a new temporary folder by default
#   RELEASE_REPO           the clone the commit is read from, this repository by default
#   RELEASE_MAIN           the branch the commit must be on, origin/main by default
#   RELEASE_ASSET_LIMIT    the largest asset in bytes, GitHub's by default: 2 GiB less one byte
#   RELEASE_PUBLIC_KEY     the project's public key, sherlockos-keyring/sherlockos.key by default

# The jobs of CI distro that must all have passed: the ISO and the installed system's disk booted
# (both in `image` since lot Q-94), its installation, and the signed repository published, so the
# ISO holds the packages machines update to.
release_jobs=(changes scripts packages image install publish)
# The headings of the notes, in their order, and the group of each lot by its prefix.
release_groups=(Bureau Evidence Sherlock Distribution Installateur Jeu Labo Langues
    # check-language: allow-next-line
    "CI et qualité" Divers)
# Release notes say nothing of how the code is written (co-authors, generated text and the like):
# a subject that does is left out, and the notes are checked again once written.
# What Sherlock does, Claude Code and its agent included, is a function of the system and stays.
# check-language: allow-next-line
release_unlisted='co-authored|generated with|sub-?agents?|sous-agents?|orchestrat'

# release_tag VERSION KIND: the tag of the next release of KIND (beta, rc or final), from the tags
# that exist, read on stdin one per line. Fails, saying why, when none may be given.
release_tag() {
    local version="$1" kind="$2" tags number
    tags="$(cat)"
    if [[ ! "$version" =~ ^20[0-9]{2}\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ ]]; then
        printf 'VERSION is "%s": a release is cut from YEAR.MAJOR.MINOR, without a suffix\n' "$version" >&2
        return 1
    fi
    if grep -qxF "v$version" <<<"$tags"; then
        printf 'v%s is released already: VERSION moves to the next version first\n' "$version" >&2
        return 1
    fi
    case "$kind" in
        beta)
            if grep -qE "^v${version//./\\.}-rc\.[0-9]+$" <<<"$tags"; then
                printf 'a release candidate of %s is out: no beta comes after it\n' "$version" >&2
                return 1
            fi
            ;;
        rc) ;;
        final)
            printf 'v%s\n' "$version"
            return 0
            ;;
        *)
            printf 'unknown kind "%s": beta, rc or final\n' "$kind" >&2
            return 1
            ;;
    esac
    number="$(sed -n "s/^v${version//./\\.}-$kind\.\([0-9]*\)$/\1/p" <<<"$tags" | sort -n | tail -n 1)"
    printf 'v%s-%s.%s\n' "$version" "$kind" "$((${number:-0} + 1))"
}

# release_title TAG CODENAME: the title of a release: the version, its codename, and the kind and
# number of a prerelease, in French (docs/releases.md).
release_title() {
    local version="${1#v}" name="$2" suffix=""
    case "$version" in
        # check-language: allow-next-line
        *-beta.*) suffix=" — bêta ${version##*.}" ;;
        *-rc.*) suffix=" — RC ${version##*.}" ;;
    esac
    printf 'SherlockOS %s%s%s\n' "${version%%-*}" "${name:+ $name}" "$suffix"
}

# release_group SUBJECT: the heading of the notes a commit of main goes under, by its lot.
release_group() {
    case "${1%%[:, ]*}" in
        S-21*) echo Installateur ;;
        D-* | C-* | P-* | UI-* | CR-*) echo Bureau ;;
        E-*) echo Evidence ;;
        A-* | M-*) echo Sherlock ;;
        S-*) echo Distribution ;;
        J-*) echo Jeu ;;
        L-*) echo Labo ;;
        I-*) echo Langues ;;
        # check-language: allow-next-line
        Q-*) echo "CI et qualité" ;;
        *) echo Divers ;;
    esac
}

# release_changes REPO RANGE: the pull requests merged in RANGE (one squashed commit each on main),
# their titles without the lot, grouped under headings, newest first.
release_changes() {
    local subject group heading
    local -A lines=()
    while IFS= read -r subject; do
        grep -qiE "$release_unlisted" <<<"$subject" && continue
        group="$(release_group "$subject")"
        subject="$(sed -E 's/^[A-Za-z0-9-]+( ?, ?[A-Za-z0-9-]+)* ?: *//' <<<"$subject")"
        lines[$group]+="- ${subject^}"$'\n'
    done < <(git -C "$1" log --first-parent --format=%s "$2")
    for heading in "${release_groups[@]}"; do
        [[ -n "${lines[$heading]:-}" ]] && printf '\n#### %s\n\n%s' "$heading" "${lines[$heading]}"
    done
    return 0
}

# Sourced by the tests for the functions above; what follows cuts the release.
if [[ "${BASH_SOURCE[0]}" != "$0" ]]; then
    return 0
fi
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
fail() {
    printf 'release: %s\n' "$*" >&2
    exit 1
}
say() {
    printf 'release: %s\n' "$*"
}

[[ $# -eq 1 ]] || fail "usage: release.sh beta | rc | final"
kind="$1"
github="${GITHUB_REPOSITORY:-}"
[[ "$github" =~ ^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$ ]] || fail "GITHUB_REPOSITORY must be owner/name"
commit="${RELEASE_COMMIT:-}"
[[ "$commit" =~ ^[0-9a-f]{40}$ ]] || fail "RELEASE_COMMIT must be a full commit hash"
repo="${RELEASE_REPO:-$here/../..}"
limit="${RELEASE_ASSET_LIMIT:-2147483647}"
[[ "$limit" =~ ^[1-9][0-9]*$ ]] || fail "RELEASE_ASSET_LIMIT must be a number of bytes"
public_key="${RELEASE_PUBLIC_KEY:-$here/sherlockos-keyring/sherlockos.key}"
[[ -f "$public_key" ]] || fail "no public key in distro/packages/sherlockos-keyring/sherlockos.key"
key="${PACMAN_SIGNING_KEY_ID:-}"
[[ "$key" =~ ^[0-9A-Fa-f]{40}$ ]] || fail "PACMAN_SIGNING_KEY_ID must be the 40 digits of the fingerprint"
[[ -n "${PACMAN_SIGNING_KEY:-}" ]] || fail "PACMAN_SIGNING_KEY is empty"
dry_run="${RELEASE_DRY_RUN:-}"

git -C "$repo" merge-base --is-ancestor "$commit" "${RELEASE_MAIN:-origin/main}" ||
    fail "$commit is not a commit of main"
version="$(git -C "$repo" show "$commit:VERSION")"
# shellcheck source=distro/packages/version.sh
. "$here/version.sh"
codename="$(version_codename "$version" <(git -C "$repo" show "$commit:distro/packages/sherlockos/release/codenames"))"
codename="${codename%%$'\t'*}"

GNUPGHOME="$(mktemp -d)"
export GNUPGHOME
work="${RELEASE_WORK:-$(mktemp -d)}"
mkdir -p "$work"
trap 'rm -rf "$GNUPGHOME" "$work"' EXIT

# The tag: from every tag and every published release of the repository. A draft of the same tag
# was left by a stopped run: it is never removed here, a person does it.
releases="$(gh api --paginate "repos/$github/releases?per_page=100")"
existing="$( {
    gh api --paginate "repos/$github/tags?per_page=100" | jq -r '.[].name'
    jq -r '.[] | select(.draft == false) | .tag_name' <<<"$releases"
} | sort -u)"
tag="$(release_tag "$version" "$kind" <<<"$existing")" || fail "no release cut"
[[ "$(jq -rs --arg tag "$tag" '[.[][] | select(.tag_name == $tag)] | length' <<<"$releases")" == 0 ]] ||
    fail "a draft $tag was left by a stopped run: remove it on the releases page, then run again"
title="$(release_title "$tag" "$codename")"
say "$title, tag $tag, from $commit"

# The last run of CI distro for this commit on main, every job green, its ISO still kept.
runs="$(gh api "repos/$github/actions/workflows/ci-distro.yml/runs?head_sha=$commit&per_page=100")"
read -r run conclusion run_url < <(jq -r '[.workflow_runs[] | select(.head_branch == "main"
    and (.event == "push" or .event == "workflow_dispatch") and .status == "completed")]
    | sort_by(.created_at) | last // {} | "\(.id) \(.conclusion) \(.html_url)"' <<<"$runs")
[[ "$run" =~ ^[0-9]+$ ]] ||
    fail "CI distro has not run to its end on $commit: run it by hand on main, then cut the release"
[[ "$conclusion" == success ]] || fail "CI distro is not green on $commit ($conclusion): $run_url"
jobs="$(gh api "repos/$github/actions/runs/$run/jobs?per_page=100")"
for job in "${release_jobs[@]}"; do
    [[ "$(jq -r --arg job "$job" '[.jobs[] | select(.name == $job) | .conclusion] | first // "missing"' <<<"$jobs")" == success ]] ||
        fail "the job $job of CI distro did not pass on $commit: $run_url"
done
[[ "$(jq -r '[.jobs[] | select(.conclusion != "success")] | length' <<<"$jobs")" == 0 ]] ||
    fail "a job of CI distro did not pass on $commit: $run_url"
[[ "$(gh api "repos/$github/actions/runs/$run/artifacts?per_page=100" |
    jq -r '[.artifacts[] | select(.name == "sherlockos-image" and .expired == false)] | length')" -ge 1 ]] ||
    fail "the ISO of $run_url is no longer kept (3 days): run CI distro by hand on main, then cut the release"

# The ISO, named after the tag.
gh run download "$run" --repo "$github" --name sherlockos-image --dir "$work/image"
shopt -s nullglob
images=("$work"/image/*.iso)
[[ ${#images[@]} -eq 1 ]] || fail "the artifact sherlockos-image of $run_url holds ${#images[@]} ISO"
out="$work/assets"
mkdir -p "$out"
iso="sherlockos-${tag#v}-x86_64.iso"
mv "${images[0]}" "$out/$iso"
size="$(stat -c %s "$out/$iso")"
iso_sum="$(cd "$out" && sha256sum -- "$iso")"

# GitHub refuses an asset of 2 GiB or more: the ISO compressed if that is enough, in parts if not.
form=iso
if [[ "$size" -gt "$limit" ]]; then
    zstd -q -T0 -19 --long=27 -o "$out/$iso.zst" "$out/$iso"
    if [[ "$(stat -c %s "$out/$iso.zst")" -le "$limit" ]]; then
        form=zst
        rm "$out/$iso"
    else
        form=parts
        rm "$out/$iso.zst"
        split --bytes="$limit" --numeric-suffixes=1 --suffix-length=2 "$out/$iso" "$out/$iso.part"
        rm "$out/$iso"
    fi
fi
assets=("$out"/sherlockos-*)
names=()
for asset in "${assets[@]}"; do
    names+=("$(basename "$asset")")
done
say "the ISO ($size bytes) as ${names[*]}"

# SHA256SUMS: every asset, and the ISO itself when it is compressed or in parts. Signed by the
# subkey, then checked against the project's public key alone.
{
    (cd "$out" && sha256sum -- "${names[@]}")
    [[ "$form" == iso ]] || printf '%s\n' "$iso_sum"
} >"$out/SHA256SUMS"
gpg --batch --quiet --import "$public_key"
printf '%s\n' "$PACMAN_SIGNING_KEY" | gpg --batch --quiet --import
gpg --batch --yes --local-user "$key!" --detach-sign --output "$out/SHA256SUMS.sig" "$out/SHA256SUMS"
gpg --batch --yes --dearmor --output "$work/public.gpg" "$public_key"
gpgv --quiet --keyring "$work/public.gpg" "$out/SHA256SUMS.sig" "$out/SHA256SUMS" 2>/dev/null ||
    fail "SHA256SUMS.sig is not a good signature of the project's key"
fingerprint="$(gpg --batch --with-colons --show-keys "$public_key" | awk -F: '$1 == "fpr" { print $10; exit }')"

# The notes: how to check the ISO, then the pull requests merged since the version before.
previous="$(git -C "$repo" describe --tags --abbrev=0 --match 'v20*' "$commit" 2>/dev/null || true)"
notes="$work/notes.md"
# The presentation of this release, when the commit has one (docs/releases/<version>.md: what is
# new, how to install, what is known not to work), first; @TAG@ and @REPO@ become the tag and the
# repository, for links and pictures at this release.
intro="docs/releases/${tag#v}.md"
# French text for the readers of the release, with its apostrophes, and Markdown's backquotes.
# shellcheck disable=SC1112,SC2016
{
    if git -C "$repo" cat-file -e "$commit:$intro" 2>/dev/null; then
        git -C "$repo" show "$commit:$intro" | sed -e "s|@TAG@|$tag|g" -e "s|@REPO@|$github|g"
        printf '\n'
    fi
    # check-language: allow-next-line
    printf '### Comment vérifier l’ISO\n\n'
    # check-language: allow-next-line
    printf 'Télécharge `SHA256SUMS`, `SHA256SUMS.sig` et l’ISO, puis, dans leur dossier :\n\n'
    printf '```sh\n'
    printf 'curl -fsSLO https://raw.githubusercontent.com/%s/%s/distro/packages/sherlockos-keyring/sherlockos.key\n' "$github" "$tag"
    # check-language: allow-next-line
    printf 'gpg --show-keys sherlockos.key   # empreinte attendue : %s\n' "$fingerprint"
    printf 'gpg --import sherlockos.key\n'
    printf 'gpg --verify SHA256SUMS.sig SHA256SUMS\n'
    printf 'sha256sum -c --ignore-missing SHA256SUMS\n```\n\n'
    case "$form" in
        zst)
            # check-language: allow-next-line
            printf 'L’ISO est compressée pour tenir dans un fichier de release : avant `sha256sum`, `zstd -d %s.zst`.\n\n' "$iso"
            ;;
        parts)
            # check-language: allow-next-line
            printf 'L’ISO est découpée en %s parties pour tenir dans les fichiers de release : avant `sha256sum`, recolle-les avec `cat %s.part* >%s`.\n\n' "${#names[@]}" "$iso" "$iso"
            ;;
    esac
    # check-language: allow-next-line
    printf '`gpg` doit dire « Good signature » (« Bonne signature »), et `sha256sum` `OK` pour chaque fichier.\n\n'
    # check-language: allow-next-line
    printf 'Construite et démarrée par la CI au commit %s ([CI distro](%s)).\n\n' "$commit" "$run_url"
    if [[ -n "$previous" ]]; then
        # check-language: allow-next-line
        printf '### Changements depuis %s\n' "$previous"
        changes="$(release_changes "$repo" "$previous..$commit")"
    else
        printf '### Changements\n'
        changes="$(release_changes "$repo" "$commit")"
    fi
    # The pull requests, folded: the presentation above says what matters.
    count="$(grep -c '^- ' <<<"$changes" || true)"
    # check-language: allow-next-line
    printf '\n<details>\n<summary>Les %s pull requests fusionnées</summary>\n' "$count"
    # check-language: allow-next-line
    printf '%s\n' "${changes:-$'\n'Aucun changement.}"
    printf '\n</details>\n'
} >"$notes"
! grep -qiE "$release_unlisted" "$notes" || fail "the notes speak of how the code is written"
[[ "$(wc -c <"$notes")" -lt 125000 ]] || fail "the notes are longer than GitHub takes (125000 characters)"

if [[ "$dry_run" == 1 ]]; then
    say "dry run: $tag would hold ${names[*]} SHA256SUMS SHA256SUMS.sig, with these notes"
    cat "$notes"
    [[ -z "${GITHUB_STEP_SUMMARY:-}" ]] || { printf '## %s\n\n' "$title"; cat "$notes"; } >>"$GITHUB_STEP_SUMMARY"
    exit 0
fi

# A draft first, then published: the tag is made on the commit only when every asset is there.
if [[ "$kind" == final ]]; then
    flags=(--latest)
else
    flags=(--prerelease --latest=false)
fi
gh release create "$tag" --repo "$github" --draft "${flags[@]}" --target "$commit" \
    --title "$title" --notes-file "$notes"
gh release upload "$tag" "${assets[@]}" "$out/SHA256SUMS" "$out/SHA256SUMS.sig" --repo "$github"
gh release edit "$tag" --repo "$github" --draft=false "${flags[@]}"
say "published $tag"
