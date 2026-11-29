#!/usr/bin/env bash
# The install key of the last preview published (lot S-24: releases tagged v<version>-beta.<n> or
# -rc.<n>, ADR 0046), downloaded into FOLDER for the upgrade test; its path is printed. Nothing is
# printed when no preview is published yet: the test then updates this run's own system.
#
#   previous.sh FOLDER       with GH_TOKEN, in the repository's checkout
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
# The key, whole or in parts when GitHub's limit of 2 GiB per asset split it (.iso.part<n>).
gh release download "$tag" --dir "$folder" --pattern '*.iso' --pattern '*.iso.part*' >&2 ||
    { printf 'previous: %s has no install key to download\n' "$tag" >&2; exit 1; }
shopt -s nullglob
parts=("$folder"/*.iso.part*)
if [[ ${#parts[@]} -gt 0 ]]; then
    mapfile -t parts < <(printf '%s\n' "${parts[@]}" | sort -V)
    cat "${parts[@]}" >"${parts[0]%.part*}"
    rm -f "${parts[@]}"
fi
keys=("$folder"/*.iso)
[[ ${#keys[@]} -eq 1 ]] || { printf 'previous: %s: one install key expected\n' "$tag" >&2; exit 1; }
printf 'previous: %s\n' "$tag" >&2
printf '%s\n' "${keys[0]}"
