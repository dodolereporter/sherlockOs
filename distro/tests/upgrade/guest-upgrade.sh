#!/bin/bash
# Given by the upgrade test (distro/tests/upgrade.sh) to the system under test through QEMU's
# fw_cfg, and run as root by its boot marker: the real sherlockos-update installs the release of
# the test drive (this run's packages, behind an index of a throwaway key), with its migrations.
# Nothing else of the system is changed but the key trusted, for the test.
set -u
drive=/run/sherlockos-upgrade
say() {
    printf 'upgrade: %s\n' "$*"
}
mkdir -p "$drive"
mount -o ro LABEL=sherlockos-test "$drive" || { say "the test drive is missing"; exit 1; }
grep -q '^\[sherlockos\]$' /etc/pacman.conf || { say "this system does not follow [sherlockos]"; exit 1; }
if ! pacman-key --add "$drive/test.asc" >/dev/null 2>&1 ||
    ! pacman-key --lsign-key "$(cat "$drive/test.fpr")" >/dev/null 2>&1; then
    say "the test key is refused"
    exit 1
fi
printf 'index_url=file://%s/repo-current/sherlockos-index.asc\nreleases_url=file://%s\n' "$drive" "$drive" \
    >/run/sherlockos-upgrade.conf
say "before: $(grep -m 1 '^VERSION=' /etc/os-release) $(grep '^BUILD_ID=' /etc/os-release)"
code=0
SHERLOCKOS_UPDATE_CONF=/run/sherlockos-upgrade.conf SHERLOCKOS_UPDATE_KEYRING="$drive/test.gpg" \
    /usr/lib/sherlockos/sherlockos-update run --now || code=$?
sed 's/^/upgrade: state /' /var/lib/sherlockos-update/state
sync
result="$(sed -n 's/^result=//p' /var/lib/sherlockos-update/state)"
say "sherlockos-update ended with status $code, result $result"
# The last preview's sherlockos-update may have skipped the migrations (its check of them could
# die of SIGPIPE): the next run, this run's own, applies them, as the timer's would on a machine.
if [[ "$code" == 0 ]] && /usr/lib/sherlockos/sherlockos-migrate status 2>/dev/null | grep -c '^pending=' >/dev/null; then
    say "migrations left by the update: $(/usr/lib/sherlockos/sherlockos-migrate status 2>/dev/null | sed -n 's/^pending=//p' | tr '\n' ' ')"
    SHERLOCKOS_UPDATE_CONF=/run/sherlockos-upgrade.conf SHERLOCKOS_UPDATE_KEYRING="$drive/test.gpg" \
        /usr/lib/sherlockos/sherlockos-update run --now || code=$?
    sed 's/^/upgrade: state /' /var/lib/sherlockos-update/state
    result="$(sed -n 's/^result=//p' /var/lib/sherlockos-update/state)"
    say "second run: status $code, result $result"
fi
# The boot marker of this run, for the restart: the bench's own file, in no package, whose checks
# follow this run's system (a preview's would check the initramfs of before). Renamed into place:
# the running marker keeps reading its own.
if [[ -f "$drive/sherlockos-boot-marker" ]]; then
    install -m 755 "$drive/sherlockos-boot-marker" /usr/local/bin/sherlockos-boot-marker.new &&
        mv -f /usr/local/bin/sherlockos-boot-marker.new /usr/local/bin/sherlockos-boot-marker
fi
# Written to the disks before the bench restarts the machine: the second run's migrations write
# the boot menu on the EFI partition (FAT, no journal), which a restart without this lost, and the
# system then started with the command line of before (lot Q-153).
sync
# installed: a new release; up-to-date: this run's own key, updated to itself.
[[ "$code" == 0 && "$result" =~ ^(installed|up-to-date)$ ]]
