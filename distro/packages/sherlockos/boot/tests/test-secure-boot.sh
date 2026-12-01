#!/usr/bin/env bash
# Tests sherlockos-secure-boot (ADR 0059, docs/secure-boot.md) on any machine with gpg: nothing
# done before `setup`; `setup` refused outside Setup Mode; then GRUB built with its key and signed
# at both EFI paths, every file GRUB reads signed and checked, the keys enrolled last, with
# Microsoft's; a changed file found by `check` and signed again alone by `sign`; the fallback path
# of another system left alone; the TPM refused without Secure Boot. sbctl, grub-mkimage, findmnt,
# systemctl and sync are stood in for. `just test-update`, and the `scripts` job of the CI.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=distro/packages/tests/fake-repo.sh
. "$here/../../../tests/fake-repo.sh"
root="$(mktemp -d)"
trap 'gpgconf --homedir "$root/state/gnupg" --kill gpg-agent 2>/dev/null || true; rm -rf "$root"' EXIT

tool="$here/../sherlockos-secure-boot"
esp="$root/esp"
install -d "$root/bin" "$esp/EFI/SherlockOS" "$esp/EFI/BOOT" "$esp/grub/sherlockos/1x" "$root/boot" \
    "$root/lib" "$root/efivars"
printf 'old grub\n' >"$esp/EFI/SherlockOS/grubx64.efi"
printf 'old grub\n' >"$esp/EFI/BOOT/BOOTX64.EFI"
printf 'menu\n' >"$esp/grub/grub.cfg"
printf 'theme\n' >"$esp/grub/sherlockos/1x/theme.txt"
printf 'env\n' >"$esp/grub/grubenv"
printf 'kernel\n' >"$root/boot/vmlinuz-linux"
printf 'image\n' >"$root/boot/initramfs-linux.img"
for module in normal linux pgp btrfs; do printf '%s\n' "$module" >"$root/lib/$module.mod"; done
log="$root/calls"
# shellcheck disable=SC2016 # expanded by the stand-ins.
{
    printf '#!/bin/bash\necho "sbctl $*" >>%q\n' "$log"
    printf 'case "$1" in\n'
    printf '  status) [[ -f %q ]] && echo "Owner GUID: x" ;;\n' "$root/sbctl-keys"
    printf '  create-keys) touch %q ;;\n' "$root/sbctl-keys"
    printf '  sign) if [[ "$2" == -o ]]; then { cat "$4"; echo signed; } >"$3"; fi ;;\n'
    printf 'esac\n'
} >"$root/bin/sbctl"
# shellcheck disable=SC2016
printf '#!/bin/bash\necho "grub-mkimage $*" >>%q\nwhile [[ $# -gt 0 ]]; do [[ "$1" == -o ]] && echo new-grub >"$2"; shift; done\n' \
    "$log" >"$root/bin/grub-mkimage"
printf '#!/bin/sh\necho 1234-ABCD\n' >"$root/bin/findmnt"
printf '#!/bin/sh\necho "systemctl $*" >>%q\n' "$log" >"$root/bin/systemctl"
printf '#!/bin/sh\necho "sync $*" >>%q\n' "$log" >"$root/bin/sync"
chmod +x "$root/bin/"*
efivar() {
    # Four bytes of attributes, then the value.
    { printf '\x07\x00\x00\x00'; printf '%b' "\\x0$2"; } >"$root/efivars/$1-8be4df61-93ca-11d2-aa0d-00e098032b8c"
}
sb() {
    PATH="$root/bin:$PATH" SHERLOCKOS_SB_STATE="$root/state" SHERLOCKOS_SB_ESP="$esp" \
        SHERLOCKOS_SB_BOOT="$root/boot" SHERLOCKOS_SB_EFIVARS="$root/efivars" SHERLOCKOS_SB_LIB="$root/lib" \
        SHERLOCKOS_SB_NOT_FALLBACK="$root/not-fallback" SHERLOCKOS_SB_TEST=1 SHERLOCKOS_SB_KEY=rsa2048 \
        "$tool" "$@"
}
fails() { ! "$@" >/dev/null 2>&1; }
status_has() { sb status | tr '\n' ' ' | grep -q "$1"; }

# Before setup: nothing.
check "not set up: enabled says no" fails sb enabled
sb sign >/dev/null
sb sign-file "$esp/grub/grub.cfg"
check "not set up: nothing signed" test ! -e "$esp/grub/grub.cfg.sig"
check "status: no chain" status_has 'chain=no'

# Setup outside Setup Mode: refused, the firmware not touched.
efivar SetupMode 0
efivar SecureBoot 0
check "outside Setup Mode: refused" fails sb setup
check "outside Setup Mode: nothing enrolled" fails grep -q enroll-keys "$log"

# Setup in Setup Mode.
efivar SetupMode 1
sb setup >/dev/null
check "GRUB built with its key, without shim" grep -q -- "--pubkey $root/state/grub.pub --disable-shim-lock" "$log"
check "GRUB with its modules built in" grep -qE 'grub-mkimage .* btrfs .*normal .*linux .*pgp' "$log"
check "the firmware's entry: GRUB signed" test "$(cat "$esp/EFI/SherlockOS/grubx64.efi")" == $'new-grub\nsigned'
check "the fallback path: GRUB signed" test "$(cat "$esp/EFI/BOOT/BOOTX64.EFI")" == $'new-grub\nsigned'
check "the kernel signed with the db key, saved for sbctl's hook" grep -qx "sbctl sign -s $root/boot/vmlinuz-linux" "$log"
for file in "$esp/grub/grub.cfg" "$esp/grub/sherlockos/1x/theme.txt" "$esp/grub/x86_64-efi/normal.mod" \
    "$root/boot/vmlinuz-linux" "$root/boot/initramfs-linux.img"; do
    check "signed: ${file#"$root"/}" gpgv --quiet --keyring "$root/state/grub.pub" "$file.sig" "$file" 2>/dev/null
done
check "grubenv left unsigned (--skip-sig)" test ! -e "$esp/grub/grubenv.sig"
check "the keys enrolled with Microsoft's, last" test "$(grep '^sbctl' "$log" | tail -n 1)" == "sbctl enroll-keys --microsoft"
# A machine stopped right after the enrollment reads every signature at its next start (lot S-31f).
check "the signatures on the disk before the keys are enrolled" \
    test "$(grep -E '^(sync|sbctl enroll|systemctl)' "$log" | sed -n '/^systemctl/,/^sbctl/p' | tr '\n' ' ')" == \
    "systemctl enable --now sherlockos-secure-boot-sign.path sync -f $esp sync -f $root/boot sync -f $root/state sbctl enroll-keys --microsoft "
check "the enrollment's mark on the disk" test "$(grep -E '^(sync|sbctl enroll)' "$log" | tail -n 1)" == "sync -f $root/state"
check "grub-btrfs's path unit enabled" grep -qx 'systemctl enable --now sherlockos-secure-boot-sign.path' "$log"
check "check: all good" sb check
check "status: chain and keys" status_has 'chain=yes keys_enrolled=yes'

# A writer that changed a file without signing it: check finds it, sign signs it alone.
printf 'menu 2\n' >"$esp/grub/grub.cfg"
check "check: the changed menu found" fails sb check
check "sign: that file alone" test "$(sb sign)" == "sherlockos-secure-boot: 1 file(s) signed again"
check "check: all good again" sb check
# A writer that signs before it renames.
printf 'menu 3\n' >"$esp/grub/grub.cfg.new"
sb sign-file "$esp/grub/grub.cfg.new"
mv "$esp/grub/grub.cfg.new.sig" "$esp/grub/grub.cfg.sig"
mv "$esp/grub/grub.cfg.new" "$esp/grub/grub.cfg"
check "sign-file: the menu's signature renamed with it" sb check
check "sign-file: the signature on the disk" grep -qx "sync -f $esp/grub/grub.cfg.new.sig" "$log"

# The agent gpg left running does not hold the signers' lock.
check "sign: the lock free after a signature" flock -n "$root/state/lock" true
# The fallback path of another system (ADR 0049) is never written.
touch "$root/not-fallback"
printf 'windows\n' >"$esp/EFI/BOOT/BOOTX64.EFI"
sb install-grub >/dev/null
check "another system's fallback path left" test "$(cat "$esp/EFI/BOOT/BOOTX64.EFI")" == windows

# The TPM: refused while Secure Boot is off.
check "TPM refused without Secure Boot" fails sb tpm-enroll
# The firmware update's bridge (ADR 0059, addendum): systemd-cryptenroll, cryptsetup, fwupdmgr and the
# boot's identifier stood in for.
printf '#!/bin/sh\necho "  device: /dev/fake-luks"\n' >"$root/bin/cryptsetup"
# shellcheck disable=SC2016 # expanded by the stand-in.
{
    printf '#!/bin/bash\necho "cryptenroll $*" >>%q\n' "$log"
    printf '[[ -f %q ]] && exit 1\n' "$root/cryptenroll-fails"
    printf '[[ "$*" == *"--tpm2-pcrs= "* ]] && echo "New TPM2 token enrolled as key slot 5."\nexit 0\n'
} >"$root/bin/systemd-cryptenroll"
# shellcheck disable=SC2016
printf '#!/bin/bash\necho "fwupdmgr $*" >>%q\nexit "$(cat %q 2>/dev/null || echo 0)"\n' "$log" "$root/fwupd-code" >"$root/bin/fwupdmgr"
chmod +x "$root/bin/cryptsetup" "$root/bin/systemd-cryptenroll" "$root/bin/fwupdmgr"
echo boot-1 >"$root/boot-id"
sbb() { SHERLOCKOS_SB_BOOT_ID="$root/boot-id" SHERLOCKOS_SB_FWUPDMGR="$root/bin/fwupdmgr" sb "$@"; }
: >"$log"
# No token: fwupd runs alone.
sbb firmware-update >/dev/null
check "no token: no bridge" test ! -e "$root/state/tpm2-bridge"
check "no token: fwupd ran" grep -qx 'fwupdmgr update --assume-yes --no-reboot-check' "$log"
check "no token: no cryptenroll" fails grep -q '^cryptenroll' "$log"
# A token: the bridge (no PCR, unlocked by the token) before fwupd.
touch "$root/state/tpm2-token"
: >"$log"
sbb firmware-update >/dev/null
check "bridge: marked with the boot and the slot" test "$(cat "$root/state/tpm2-bridge")" == "boot-1 5 0"
check "bridge: no PCR, unlocked by the TPM2" grep -qx 'cryptenroll --unlock-tpm2-device=auto --tpm2-device=auto --tpm2-pcrs= /dev/fake-luks' "$log"
check "bridge: before fwupd" test "$(grep -n -m1 '^cryptenroll' "$log" | cut -d: -f1)" -lt "$(grep -n '^fwupdmgr' "$log" | cut -d: -f1)"
# The same start: nothing sealed yet.
sbb tpm-reseal >/dev/null
check "same start: the bridge stays" test -f "$root/state/tpm2-bridge"
# The next start: sealed to the new PCR 7 with every other TPM2 token wiped, the bridge gone.
echo boot-2 >"$root/boot-id"
: >"$log"
sbb tpm-reseal >/dev/null
check "reseal: unlocked by the bridge, PCR 7, old tokens wiped" \
    grep -qx 'cryptenroll --unlock-tpm2-device=auto --tpm2-device=auto --tpm2-pcrs=7 --wipe-slot=tpm2 /dev/fake-luks' "$log"
check "reseal: the bridge's mark gone" test ! -e "$root/state/tpm2-bridge"
check "reseal: the token's mark kept" test -f "$root/state/tpm2-token"
check "reseal: nothing left to do" sbb tpm-reseal
# The update failed: the bridge goes at once, its slot alone.
echo 1 >"$root/fwupd-code"
echo boot-3 >"$root/boot-id"
: >"$log"
check "failed update reported" fails sbb firmware-update
check "failed update: the bridge's slot wiped" grep -qx 'cryptenroll --unlock-tpm2-device=auto --wipe-slot=5 /dev/fake-luks' "$log"
check "failed update: no mark left" test ! -e "$root/state/tpm2-bridge"
# Nothing left to install (2): the bridge goes, no error.
echo 2 >"$root/fwupd-code"
sbb firmware-update >/dev/null
check "nothing to install: no mark left" test ! -e "$root/state/tpm2-bridge"
rm -f "$root/fwupd-code"
# A reseal that fails: the bridge is removed alone; when that fails too, kept, retried at each start.
sbb firmware-update >/dev/null
echo boot-4 >"$root/boot-id"
touch "$root/cryptenroll-fails"
for _ in 1 2; do
    fails sbb tpm-reseal
    check "bridge kept while it cannot go" test -f "$root/state/tpm2-bridge"
done
check "tries counted" test "$(cat "$root/state/tpm2-bridge")" == "boot-3 5 2"
check "from the third start: a warning, the mark kept" \
    test "$(sbb tpm-reseal 2>&1 || true)" == "sherlockos-secure-boot: WARNING: the TPM2 bridge could not be removed at 3 starts: run tpm-remove, then tpm-enroll"
check "the mark is still there" test -f "$root/state/tpm2-bridge"
rm -f "$root/cryptenroll-fails"
# tpm-enroll and tpm-remove never leave a mark behind.
touch "$root/state/tpm2-bridge"
printf '#!/bin/sh\nexit 0\n' >"$root/bin/mkinitcpio"
chmod +x "$root/bin/mkinitcpio"
sbb tpm-remove >/dev/null
check "tpm-remove: the bridge's mark gone" test ! -e "$root/state/tpm2-bridge"
checks_end
