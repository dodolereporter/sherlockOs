#!/usr/bin/env bash
# Tests the sherlockos-update package and its notifier in the Arch container: the files where
# systemd, polkit and Control Room look for them, units systemd accepts, and the notifier's texts
# and actions with notify-send and systemctl stood in for. `just test-update`, and the `scripts`
# job of the CI.
set -euo pipefail

repo=/repo
# shellcheck source=distro/arch/setup.sh
. "$repo/distro/arch/setup.sh"
# shellcheck source=distro/packages/tests/fake-repo.sh
. "$repo/distro/packages/tests/fake-repo.sh"
arch_setup gnupg libxml2 >/dev/null

not() {
    ! "$@" >/dev/null 2>&1
}
root="$(mktemp -d)"
chmod 755 "$root"
trap 'rm -rf "$root"' EXIT
install -d "$root/build"
cp "$repo/distro/packages/sherlockos-update/PKGBUILD" "$repo"/distro/update/sherlockos-update* \
    "$repo"/distro/update/sherlockos-pacnew "$repo"/distro/update/sherlockos-module@.service \
    "$repo"/distro/update/sherlockos-migrate "$repo"/distro/update/*.{timer,rules,policy} \
    "$repo"/distro/update/update.{conf,schema.json} "$root/build/"
# A migration of the test, to see it shipped.
printf '#!/bin/sh\nexit 0\n' >"$root/build/0001-test"
chown -R builder:builder "$root/build"
(cd "$root/build" && runuser -u builder -- env SHERLOCKOS_PKGVER=1.0 makepkg --noconfirm --nodeps >/dev/null)
check "the package installs, with its dependencies" \
    pacman -U --noconfirm "$root"/build/sherlockos-update-1.0-1-any.pkg.tar.zst
for file in /usr/lib/sherlockos/sherlockos-update /usr/lib/sherlockos/sherlockos-update-notify \
    /usr/lib/sherlockos/sherlockos-pacnew /usr/lib/sherlockos/sherlockos-migrate /usr/lib/sherlockos/migrations/0001-test \
    /usr/lib/sherlockos/sherlockos-update-settings; do
    check "$file is a program" test -x "$file"
done
for file in /etc/sherlockos/update.conf /usr/share/sherlockos/update.schema.json \
    /usr/share/polkit-1/rules.d/50-sherlockos-update.rules /usr/share/polkit-1/actions/org.sherlockos.update.policy \
    /usr/share/polkit-1/rules.d/50-sherlockos-module.rules /usr/lib/sherlockos/sherlockos-update-modules; do
    check "$file is installed" test -f "$file"
done
check "the modules' functions are sourced, not run" test ! -x /usr/lib/sherlockos/sherlockos-update-modules
check "pkexec runs the settings, and nothing else, for the action" grep -q \
    '<annotate key="org.freedesktop.policykit.exec.path">/usr/lib/sherlockos/sherlockos-update-settings</annotate>' \
    /usr/share/polkit-1/actions/org.sherlockos.update.policy
check "the policy is well-formed XML" xmllint --noout /usr/share/polkit-1/actions/org.sherlockos.update.policy
check "the settings are kept on upgrade" grep -q 'etc/sherlockos/update.conf' <(pacman -Qii sherlockos-update)
check "the timer is enabled by the package" \
    test "$(readlink /usr/lib/systemd/system/timers.target.wants/sherlockos-update.timer)" == ../sherlockos-update.timer
for unit in sherlockos-update.service sherlockos-update-now.service sherlockos-update-check.service \
    sherlockos-update.timer; do
    check "systemd accepts $unit" systemd-analyze verify "/usr/lib/systemd/system/$unit"
done
# The template of the modules, verified through an instance of it.
install -d "$root/units"
ln -s /usr/lib/systemd/system/sherlockos-module@.service "$root/units/sherlockos-module@add-office.service"
check "systemd accepts sherlockos-module@add-office.service" \
    systemd-analyze verify "$root/units/sherlockos-module@add-office.service"
# Read, then refused as a command: the settings are read, nothing runs.
check "the settings installed are valid: nothing ignored" \
    not grep -q ignored <(/usr/lib/sherlockos/sherlockos-update run --read-only 2>&1 || true)

# The notifier, as the user would run it: notify-send answers $root/answer, systemctl is logged.
install -d "$root/bin"
cat >"$root/bin/notify-send" <<'STUB'
#!/usr/bin/env bash
printf '%s\n' "$@" >"$FAKE_ROOT/notification"
[[ " $* " != *" --wait "* ]] || cat "$FAKE_ROOT/answer"
STUB
cat >"$root/bin/systemctl" <<'STUB'
#!/usr/bin/env bash
printf '%s\n' "$*" >>"$FAKE_ROOT/systemctl"
STUB
chmod +x "$root/bin/"*
export PATH="$root/bin:$PATH" FAKE_ROOT="$root"
notify=/usr/lib/sherlockos/sherlockos-update-notify

check "installed: a notification" "$notify" installed 1 12
# check-language: allow-next-line
check "« SherlockOS est à jour »" grep -qx 'SherlockOS est à jour' "$root/notification"
# check-language: allow-next-line
check "one update, singular" grep -qx '1 mise à jour installée.' "$root/notification"
check "without an action" not grep -q -- --action "$root/notification"
echo restart >"$root/answer"
check "restart: a notification" "$notify" restart 3 12
# check-language: allow-next-line
check "with the action « Redémarrer »" grep -qx -- '--action=restart=Redémarrer' "$root/notification"
# check-language: allow-next-line
check "three updates, plural" grep -q '^3 mises à jour installées\.' "$root/notification"
check "chosen, it restarts" grep -qx reboot "$root/systemctl"
echo install >"$root/answer"
check "ready: a notification" "$notify" ready 2
# check-language: allow-next-line
check "chosen, « Installer » starts the update now" \
    grep -qx 'start --no-block sherlockos-update-now.service' "$root/systemctl"
echo "" >"$root/answer"
check "problems: the snapshot to go back to is named" "$notify" problems 2 41
# check-language: allow-next-line
check "in the text" grep -q '(instantané 41)\.$' "$root/notification"
echo "" >"$root/answer"
check "rolled-back: a notification" "$notify" rolled-back 0 41
# check-language: allow-next-line
check "« La mise à jour a été annulée »" grep -qx 'La mise à jour a été annulée' "$root/notification"
# check-language: allow-next-line
check "the restart goes back, the snapshot named" grep -q 'retrouver le système précédent (instantané 41)\.$' "$root/notification"
# check-language: allow-next-line
check "with the action « Redémarrer »" grep -qx -- '--action=restart=Redémarrer' "$root/notification"
# A failure offers Sherlock (lot A-32): his panel opens with a request written in it.
cat >"$root/bin/launcher" <<'STUB'
#!/usr/bin/env bash
printf '%s\n' "$@" >"$FAKE_ROOT/launcher"
STUB
chmod +x "$root/bin/launcher"
export SHERLOCKOS_BIN="$root/bin"
echo explain >"$root/answer"
check "error: a notification" "$notify" error
# check-language: allow-next-line
check "with the actions « Expliquer » and « Réparer »" \
    grep -qx -- '--action=explain=Expliquer' "$root/notification"
# check-language: allow-next-line
check "and « Réparer »" grep -qx -- '--action=repair=Réparer' "$root/notification"
check "explain: Sherlock's panel is asked, with --ask" grep -qx -- '--ask' "$root/launcher"
# check-language: allow-next-line
check "the request asks to change nothing" grep -q 'Ne change rien' "$root/launcher"
echo repair >"$root/answer"
check "problems: a notification" "$notify" problems 2 41
# check-language: allow-next-line
check "repair: the request asks for a repair" grep -q 'propose-moi de le réparer' "$root/launcher"
echo installed-nothing >"$root/answer"
check "installed: no Sherlock action" "$notify" installed 1
check "without the action « Expliquer »" not grep -q -- '--action=explain' "$root/notification"
check "an unknown kind is refused" not "$notify" whatever
# shellcheck disable=SC2016 # not expanded, on purpose.
check "a count that is not a number is not shown" "$notify" installed '$(reboot)'
# check-language: allow-next-line
check "it shows zero" grep -qx '0 mise à jour installée.' "$root/notification"
checks_end
