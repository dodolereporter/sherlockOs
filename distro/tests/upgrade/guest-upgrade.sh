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
# What the migrations say once the packages are in, for a run whose migrations did not apply.
migrations="$(/usr/lib/sherlockos/sherlockos-migrate status 2>&1)"
say "migrations: status $? said: $(tr '\n' ' ' <<<"$migrations")"
say "migrations shipped: $(find /usr/lib/sherlockos/migrations -mindepth 1 -printf "%m %f " 2>&1)"
say "journal of the migrations: $(tail -n 8 /var/log/sherlockos/migrations.log 2>&1 | tr '\n' ' ')"
sync
result="$(sed -n 's/^result=//p' /var/lib/sherlockos-update/state)"
say "sherlockos-update ended with status $code, result $result"
# installed: a new release; up-to-date: this run's own key, updated to itself.
[[ "$code" == 0 && "$result" =~ ^(installed|up-to-date)$ ]]
