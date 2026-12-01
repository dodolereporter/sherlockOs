#!/usr/bin/env bash
# Tests previous.sh against a fake gh and a throwaway key, on any machine with bash, gpg and
# coreutils (zstd for the compressed key): no preview, the last one chosen, the key whole, in parts
# or compressed, and refused when SHA256SUMS is not signed or does not match. `just test-update`,
# and the `scripts` job of the CI.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=distro/packages/tests/fake-repo.sh
. "$here/../../packages/tests/fake-repo.sh"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT
not() {
    ! "$@" >/dev/null 2>&1
}
export GNUPGHOME="$root/gnupg"
install -d -m 700 "$GNUPGHOME"
gpg --batch --quiet --pinentry-mode loopback --passphrase '' --quick-generate-key "test key" ed25519 sign never
gpg --batch --armor --export "test key" >"$root/key.asc"
export PREVIOUS_KEY="$root/key.asc"

# gh: the releases are the folders of $FAKE_RELEASES, listed newest first as GitHub does.
install -d "$root/bin" "$root/releases"
cat >"$root/bin/gh" <<'STUB'
#!/usr/bin/env bash
case "$1 $2" in
    "release list") ls -1t "$FAKE_RELEASES" ;;
    "release view") cat "$FAKE_RELEASES/$3.body" 2>/dev/null ;;
    "release download")
        tag="$3"; shift 3
        while [[ $# -gt 0 ]]; do
            case "$1" in
                --dir) dir="$2"; shift ;;
                --pattern) patterns+=("$2"); shift ;;
            esac
            shift
        done
        for file in "$FAKE_RELEASES/$tag"/*; do
            for pattern in "${patterns[@]}"; do
                # shellcheck disable=SC2053 # a glob, as gh reads it.
                [[ "${file##*/}" == $pattern ]] && cp "$file" "$dir/" && break
            done
        done
        ;;
esac
STUB
chmod +x "$root/bin/gh"
export PATH="$root/bin:$PATH" FAKE_RELEASES="$root/releases"
previous="$here/previous.sh"

# release TAG FORM: a release whose key is whole, in parts or compressed, with its SHA256SUMS signed.
release() {
    local folder="$root/releases/$1" iso="sherlockos-${1#v}-x86_64.iso"
    install -d "$folder"
    head -c 300000 /dev/urandom >"$folder/$iso"
    (cd "$folder" && sha256sum "$iso" >SHA256SUMS)
    case "$2" in
        parts)
            split -b 100000 -d -a 2 "$folder/$iso" "$folder/$iso.part"
            rm "$folder/$iso"
            ;;
        zst)
            zstd -q --rm "$folder/$iso"
            ;;
    esac
    (cd "$folder" && { sha256sum ./*.part* ./*.zst 2>/dev/null || true; } | sed 's| \./| |' >>SHA256SUMS)
    gpg --batch --yes --detach-sign --output "$folder/SHA256SUMS.sig" "$folder/SHA256SUMS"
    sleep 1
}

check "no preview: nothing printed" test -z "$("$previous" "$root/out" 2>/dev/null)"
release v2027.0.0-beta.1 whole
install -d "$root/releases/repo-2026.12.01-1"
check "a preview whole: its key" test "$("$previous" "$root/out" 2>/dev/null)" == \
    "$root/out/sherlockos-2027.0.0-beta.1-x86_64.iso"
release v2027.0.0-beta.2 parts
check "the last preview, in parts: put back together" test "$("$previous" "$root/out" 2>/dev/null)" == \
    "$root/out/sherlockos-2027.0.0-beta.2-x86_64.iso"
check "whole again" cmp -s "$root/out/sherlockos-2027.0.0-beta.2-x86_64.iso" \
    <(cat "$root/releases/v2027.0.0-beta.2"/*.part*)
if command -v zstd >/dev/null; then
    release v2027.0.0-beta.10 zst
    check "beta.10 after beta.2, compressed: decompressed" test "$("$previous" "$root/out" 2>/dev/null)" == \
        "$root/out/sherlockos-2027.0.0-beta.10-x86_64.iso"
else
    printf 'skip  the compressed key: no zstd on this machine\n'
    release v2027.0.0-beta.10 whole
fi
echo "$(printf "0%.0s" {1..64})  sherlockos-2027.0.0-beta.10-x86_64.iso" >"$root/releases/v2027.0.0-beta.10/SHA256SUMS.new"
cat "$root/releases/v2027.0.0-beta.10/SHA256SUMS.new" >>"$root/releases/v2027.0.0-beta.10/SHA256SUMS"
check "a key without the packages it installs: none said" test ! -e "$root/out/packages"
release v2027.0.0-beta.11 whole
printf 'Notes\n<!-- sherlockos-packages: tag=repo-2026.12.02-1 arch_snapshot=2026/11/27 -->\n' \
    >"$root/releases/v2027.0.0-beta.11.body"
check "a network key: its key" test "$("$previous" "$root/out" 2>/dev/null)" == \
    "$root/out/sherlockos-2027.0.0-beta.11-x86_64.iso"
check "  and the release of the packages it installs" test "$(cat "$root/out/packages")" == \
    "$(printf 'tag=repo-2026.12.02-1\narch_snapshot=2026/11/27')"
rm -rf "$root/releases/v2027.0.0-beta.11" "$root/releases/v2027.0.0-beta.11.body"
check "SHA256SUMS changed after its signature: refused" not "$previous" "$root/out"
gpg --batch --yes --detach-sign --output "$root/releases/v2027.0.0-beta.10/SHA256SUMS.sig" \
    "$root/releases/v2027.0.0-beta.10/SHA256SUMS"
check "a key that does not match its sum: refused" not "$previous" "$root/out"
checks_end
