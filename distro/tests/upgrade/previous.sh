#!/usr/bin/env bash
# The install key of the last preview published (lot S-24: releases tagged v<version>-beta.<n> or
# -rc.<n>, ADR 0046, docs/releases.md), downloaded into FOLDER for the upgrade test, checked against
# the release's SHA256SUMS and its signature by the project key; its path is printed. Nothing is
# printed when no preview is published yet: the test then updates this run's own system.
#
#   previous.sh FOLDER       with GH_TOKEN, in the repository's checkout
#
# PREVIOUS_KEY: another public key than sherlockos-keyring's, for the tests only.
set -euo pipefail

folder="${1:?usage: previous.sh FOLDER}"
tag="$(gh release list --limit 200 --exclude-drafts --json tagName --jq '.[].tagName' |
    grep -E '^v[0-9]{4}\.[0-9]+\.[0-9]+-(beta|rc)\.[0-9]+$' | sort -V | tail -n 1 || true)"
if [[ -z "$tag" ]]; then
    printf 'previous: no preview published yet\n' >&2
    exit 0
fi
rm -rf "$folder"
mkdir -p "$folder"
# The key as lot S-24 publishes it (docs/releases.md): whole (.iso), compressed (.iso.zst), or in
# parts (.iso.part01…) under GitHub's limit of 2 GiB per asset; and SHA256SUMS, signed.
gh release download "$tag" --dir "$folder" --pattern '*.iso' --pattern '*.iso.zst' \
    --pattern '*.iso.part*' --pattern SHA256SUMS --pattern SHA256SUMS.sig >&2 ||
    { printf 'previous: %s cannot be downloaded\n' "$tag" >&2; exit 1; }
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
keyring="$folder/sherlockos.gpg"
gpg --dearmor <"${PREVIOUS_KEY:-$here/../../packages/sherlockos-keyring/sherlockos.key}" >"$keyring"
gpgv --keyring "$keyring" "$folder/SHA256SUMS.sig" "$folder/SHA256SUMS" >&2 ||
    { printf 'previous: the SHA256SUMS of %s is not signed by the project key\n' "$tag" >&2; exit 1; }
(cd "$folder" && sha256sum --quiet --strict -c --ignore-missing SHA256SUMS) >&2 ||
    { printf 'previous: a file of %s does not match its SHA256SUMS\n' "$tag" >&2; exit 1; }
shopt -s nullglob
parts=("$folder"/*.iso.part*)
if [[ ${#parts[@]} -gt 0 ]]; then
    mapfile -t parts < <(printf '%s\n' "${parts[@]}" | sort -V)
    cat "${parts[@]}" >"${parts[0]%.part*}"
    rm -f "${parts[@]}"
fi
for packed in "$folder"/*.iso.zst; do
    zstd -q -d --long=27 --rm "$packed"
done
keys=("$folder"/*.iso)
[[ ${#keys[@]} -eq 1 ]] || { printf 'previous: %s: one install key expected\n' "$tag" >&2; exit 1; }
# The key itself is listed too when it was compressed or cut: checked once whole.
grep -q " \*\?$(basename "${keys[0]}")\$" "$folder/SHA256SUMS" ||
    { printf 'previous: the SHA256SUMS of %s does not list %s\n' "$tag" "$(basename "${keys[0]}")" >&2; exit 1; }
(cd "$folder" && sha256sum --quiet --strict -c --ignore-missing SHA256SUMS) >&2 ||
    { printf 'previous: the install key of %s does not match its SHA256SUMS\n' "$tag" >&2; exit 1; }
printf 'previous: %s, its SHA256SUMS signed by the project key\n' "$tag" >&2
printf '%s\n' "${keys[0]}"
