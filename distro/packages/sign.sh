#!/usr/bin/env bash
# Signs the packages and the database of distro/output/repo with the project's key, in the Arch
# container (distro/arch/container.sh, as root), after build.sh. How to use it and how the key is
# made: docs/packages.md.
#
# Environment variables, from the secrets of the GitHub repository in the CI:
#   PACMAN_SIGNING_KEY      the secret key, armored (gpg --armor --export-secret-subkeys)
#   PACMAN_SIGNING_KEY_ID   the fingerprint of the signing (sub)key
#
# Run apart from build.sh on purpose: the key never enters the container where the recipe's code
# runs.
set -euo pipefail

output="${REPO_DIR:-/repo/distro/output/repo}"

fail() {
    printf 'sign: %s\n' "$*" >&2
    exit 1
}

[[ -f "$output/sherlockos.db.tar.zst" ]] || fail "no repository in distro/output/repo: build.sh first"
[[ -n "${PACMAN_SIGNING_KEY:-}" ]] || fail "PACMAN_SIGNING_KEY is empty"
key="${PACMAN_SIGNING_KEY_ID:-}"
[[ "$key" =~ ^[0-9A-Fa-f]{40}$ ]] || fail "PACMAN_SIGNING_KEY_ID must be the 40 hexadecimal digits of the fingerprint"

# A keyring of its own, thrown away at the end, with the key and nothing else.
GNUPGHOME="$(mktemp -d)"
export GNUPGHOME
give_back() {
    rm -rf "$GNUPGHOME"
    chown -R "${HOST_UID:-1000}:${HOST_GID:-1000}" "$output" 2>/dev/null || true
}
trap give_back EXIT
printf '%s\n' "$PACMAN_SIGNING_KEY" | gpg --batch --quiet --import
unset PACMAN_SIGNING_KEY

cd "$output"
# A package reused from the release published (reuse.sh, lot S-37) keeps its signature when it is
# a good one of this very subkey (not of one replaced since, which pacman may refuse once expired);
# any other package is signed, and any other signature replaced.
for package in ./*.pkg.tar.zst; do
    if [[ -f "$package.sig" ]]; then
        signer="$(gpg --batch --status-fd 1 --verify "$package.sig" "$package" 2>/dev/null |
            awk '$2 == "VALIDSIG" { print $3 }' || true)"
        [[ "${signer^^}" != "${key^^}" ]] || continue
    fi
    gpg --batch --yes --detach-sign --no-armor --local-user "$key!" "$package"
done
# The database again, from scratch, with the signatures of the packages and its own.
rm -f sherlockos.db* sherlockos.files*
repo-add --quiet --sign --key "$key" sherlockos.db.tar.zst ./*.pkg.tar.zst
for link in sherlockos.db sherlockos.files; do
    cp --remove-destination "$link.tar.zst" "$link"
    cp --remove-destination "$link.tar.zst.sig" "$link.sig"
done
rm -f DEVELOPMENT
printf 'sign: packages and database signed by %s\n' "$key"
