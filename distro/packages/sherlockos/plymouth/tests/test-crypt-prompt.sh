#!/usr/bin/env bash
# Tests the encrypted disk's question in the system's language (lot S-21h, docs/splash.md), on any
# machine with bash and a POSIX sh: the install hook's text by language, the run hook's plymouth
# that changes the question of encrypt's ask-for-password only, and the drop-in that puts the hook
# right before encrypt. `just test-update`, and the `scripts` job of the CI.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=distro/packages/tests/fake-repo.sh
. "$here/../../../tests/fake-repo.sh"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT

# The install hook: the text of the system's language, French or else English.
install -d "$root/build/etc"
# The French text (check-language: allow-next-line)
for case in "fr_FR.UTF-8:Mot de passe du disque chiffré" "en_US.UTF-8:Password of the encrypted disk"; do
    printf 'LANG=%s\n' "${case%%:*}" >"$root/locale.conf"
    (
        add_runscript() { :; }
        export BUILDROOT="$root/build" SHERLOCKOS_LOCALE_CONF="$root/locale.conf"
        # shellcheck source=distro/packages/sherlockos/plymouth/crypt-prompt.install
        . "$here/../crypt-prompt.install"
        build
    )
    check "LANG ${case%%:*}: « ${case#*:} »" grep -qx "SHERLOCKOS_CRYPT_PROMPT='${case#*:}'" "$root/build/etc/sherlockos-crypt-prompt"
done

# The run hook, in a POSIX shell as busybox's ash: plymouth stood in for by a program that prints
# its arguments one per line.
install -d "$root/bin"
# shellcheck disable=SC2016 # expanded by the stand-in.
printf '#!/bin/sh\nfor a in "$@"; do printf "%%s\\n" "$a"; done\n' >"$root/bin/plymouth"
chmod +x "$root/bin/plymouth"
run() {
    # The French text (check-language: allow-next-line)
    PATH="$root/bin:$PATH" SHERLOCKOS_CRYPT_PROMPT='Mot de passe du disque chiffré' sh -c \
        ". '$here/../crypt-prompt.hook'; command -v plymouth >/dev/null && plymouth \"\$@\"" sh "$@"
}
said="$(run ask-for-password --prompt="A password is required to access the sherlockos volume" \
    --command="cryptsetup open --type luks --key-file=- /dev/vda3 sherlockos")"
# The French text (check-language: allow-next-line)
expected=$'ask-for-password\n--prompt=Mot de passe du disque chiffré\n--command=cryptsetup open --type luks --key-file=- /dev/vda3 sherlockos'
check "encrypt's question replaced, its command kept whole" test "$said" == "$expected"
check "any other call left as it is" test "$(run show-splash --prompt=x)" == $'show-splash\n--prompt=x'

# encrypt's --ping, recorded: plymouth answering, then not (lot S-31).
not() {
    ! "$@" >/dev/null 2>&1
}
export SHERLOCKOS_CRYPT_RECORD="$root/record"
check "a ping plymouth answers is answered" run --ping
check "  and recorded as asked through plymouth" grep -q '^sherlockos-crypt-prompt: asked=plymouth uptime=' "$root/record"
check "  with the screens and the consoles, on one line" grep -q ' screens=.* consoles=' "$root/record"
printf '#!/bin/sh\nexit 1\n' >"$root/bin/plymouth"
check "a ping plymouth does not answer fails" not run --ping
check "  and is recorded as asked on the console" grep -q '^sherlockos-crypt-prompt: asked=console ' "$root/record"
unset SHERLOCKOS_CRYPT_RECORD
check "a run_hook, so that mkinitcpio lists the hook in the init's HOOKS" \
    sh -c ". '$here/../crypt-prompt.hook'; command -v run_hook >/dev/null"

# The drop-in, read by mkinitcpio after the installer's (zz-sherlockos-luks.conf).
hooks() {
    # shellcheck disable=SC2016 # expanded by the inner bash.
    bash -c 'HOOKS=('"$1"'); . "$0"; . "$0"; printf "%s " "${HOOKS[@]}"' "$here/../zz-sherlockos-plymouth.conf"
}
check "before encrypt, plymouth after udev, read twice" test "$(hooks 'base udev keyboard keymap block encrypt filesystems')" == \
    "base udev plymouth keyboard keymap block sherlockos-crypt-prompt encrypt filesystems "
check "nothing without encrypt" test "$(hooks 'base udev block filesystems')" == "base udev plymouth block filesystems "
check "the key's archiso left as it is" test "$(hooks 'base udev archiso block')" == "base udev archiso block "
checks_end
