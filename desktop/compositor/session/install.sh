#!/bin/sh
# Prints the commands that install the session for the login screen, from the release build of
# the repository given as argument. Runs nothing as root: the author copies the commands.
set -eu

repo="${1:-$PWD}"
dest=/usr/local/libexec/sherlockos
sessions=/usr/share/wayland-sessions
applications=/usr/local/share/applications
# The application icons, a hicolor theme that only the session sees (sherlockos-session puts
# this folder first in XDG_DATA_DIRS).
data=/usr/local/share/sherlockos
programs="compositor bar dock launcher sherlockos-apps sherlockos-gpu-run sherlockos-clipboard sherlockos-companion notifications evidence sherlockos-lock control-room sherlockos-autostart sherlock-portal sherlockd sherlock-app sherlock-conversations sherlockos-games"

icons=/usr/local/share/icons
themes="sherlockos sherlockos-light"
for theme in $themes; do
	if [ ! -f "$repo/target/cursors/$theme/index.theme" ]; then
		echo "missing $repo/target/cursors/$theme: just cursors" >&2
		exit 1
	fi
done

if [ ! -f "$repo/target/icons/sherlockos/index.theme" ]; then
	echo "missing $repo/target/icons/sherlockos: just icons" >&2
	exit 1
fi

if [ ! -d "$repo/target/wallpapers/first-clue" ]; then
	echo "missing $repo/target/wallpapers: just wallpapers" >&2
	exit 1
fi

# The release build of CARGO_TARGET_DIR, where `just install-session` has just built it; every
# program up to date with the sources of this repository, or nothing is printed.
. "$(dirname "$0")/built.sh"
release=$(release_dir "$repo")
check_built "$repo" "$release" $programs

# The paths are quoted in the commands: they may hold spaces.
quote() {
	printf "'%s'" "$(printf '%s' "$1" | sed "s/'/'\\\\''/g")"
}
q=$(quote "$repo")
cat <<EOF
# Run as root to install the SherlockOS session (shown by the login screen as "SherlockOS"):

sudo install -d $dest $applications $data/icons
sudo install -m 755 $(for p in $programs; do printf '%s/%s ' "$(quote "$release")" "$p"; done)$dest/
sudo install -m 755 $q/desktop/compositor/session/sherlockos-session $q/desktop/compositor/session/sherlockos-mode $dest/
# Evidence and Sherlock's application, the programs meant for the user, where the session's PATH
# finds them (their desktop entries run \`evidence\` and \`sherlock-app\`); the others stay out
# of the PATH:
sudo ln -sf $dest/evidence /usr/local/bin/evidence
sudo ln -sf $dest/sherlock-app /usr/local/bin/sherlock-app
# The entry names the packaged folder (/usr/lib/sherlockos): here, the one of this install.
sed 's|/usr/lib/sherlockos|$dest|' $q/desktop/compositor/session/sherlockos.desktop | sudo install -D -m 644 /dev/stdin $sessions/sherlockos.desktop
sed 's|/usr/lib/sherlockos|$dest|' $q/desktop/compositor/session/sherlockos-game.desktop | sudo install -D -m 644 /dev/stdin $sessions/sherlockos-game.desktop
sudo install -m 644 $q/desktop/evidence/evidence.desktop $applications/
sudo install -m 644 $q/desktop/control-room/control-room.desktop $applications/
sudo install -m 644 $q/desktop/sherlock-app/sherlock-app.desktop $applications/
# The wallpapers, which the compositor and Control Room look for in <data folder>/sherlockos:
sudo rm -rf $data/wallpapers
sudo cp -r $q/target/wallpapers $data/wallpapers
sudo cp -r $q/desktop/sherlock-ui/icons/hicolor $data/icons/
# The pictures of the lock screen, dark and light (lot D-25b):
sudo install -D -m 644 $q/assets/lock/lock-dark.jpg $data/lock/lock-dark.jpg
sudo install -D -m 644 $q/assets/lock/lock-light.jpg $data/lock/lock-light.jpg
# The PAM service of the lock screen (lot D-25a):
sudo install -m 644 $q/desktop/lock/pam/sherlockos-lock /etc/pam.d/sherlockos-lock
# No program of the user may trace the lock screen or the compositor (lot D-25k):
sudo install -m 644 $q/distro/sysctl.d/60-sherlockos-ptrace.conf /etc/sysctl.d/
sudo sysctl -p /etc/sysctl.d/60-sherlockos-ptrace.conf
# Which portal backend serves the session (xdg-desktop-portal reads it from XDG_DATA_DIRS):
sudo install -D -m 644 $q/desktop/compositor/session/sherlockos-portals.conf $data/xdg-desktop-portal/sherlockos-portals.conf
# Our portal backend, for screen sharing (lot D-28d): where xdg-desktop-portal finds it, and how
# the bus starts it.
sudo install -D -m 644 $q/desktop/portal/session/sherlockos.portal /usr/share/xdg-desktop-portal/portals/sherlockos.portal
sed 's|/usr/lib/sherlockos|$dest|' $q/desktop/portal/session/org.freedesktop.impl.portal.desktop.sherlockos.service | sudo install -D -m 644 /dev/stdin /usr/local/share/dbus-1/services/org.freedesktop.impl.portal.desktop.sherlockos.service
# The cursor themes, their aliases kept as links:
sudo install -d $icons
sudo rm -rf $(for t in $themes; do printf '%s/%s ' "$icons" "$t"; done)
sudo cp -R $(for t in $themes; do printf '%s/target/cursors/%s ' "$q" "$t"; done)$icons/
# SherlockOS's icon theme, which the bar, the dock, the launcher and Evidence look in first
# (lot UI-13):
sudo rm -rf $icons/SherlockOS
sudo cp -R $q/target/icons/sherlockos $icons/SherlockOS

# To remove it:
#   sudo rm -r $dest $data $sessions/sherlockos.desktop $sessions/sherlockos-game.desktop /usr/local/bin/evidence /usr/local/bin/sherlock-app $applications/evidence.desktop $applications/control-room.desktop $applications/sherlock-app.desktop /etc/pam.d/sherlockos-lock /etc/sysctl.d/60-sherlockos-ptrace.conf
#   sudo rm /usr/share/xdg-desktop-portal/portals/sherlockos.portal /usr/local/share/dbus-1/services/org.freedesktop.impl.portal.desktop.sherlockos.service
#   sudo rm -r $(for t in $themes; do printf '%s/%s ' "$icons" "$t"; done) $icons/SherlockOS
EOF

# The compositor needs libseat at run time (seatd or logind behind it). ldconfig is in the
# administrator's PATH only.
ldconfig=$(command -v ldconfig || true)
for candidate in /sbin/ldconfig /usr/sbin/ldconfig; do
	if [ -z "$ldconfig" ] && [ -x "$candidate" ]; then
		ldconfig=$candidate
	fi
done
if [ -n "$ldconfig" ] && ! "$ldconfig" -p | grep -q 'libseat\.so\.1 '; then
	echo
	echo "# libseat is missing:"
	echo "sudo apt install libseat1"
fi

# What the session starts when it is there (see "Everyday services" in docs/compositor.md).
missing=""
have() {
	command -v "$1" >/dev/null 2>&1 || [ -x "$2" ]
}
have xdg-desktop-portal /usr/libexec/xdg-desktop-portal || missing="$missing xdg-desktop-portal"
have xdg-desktop-portal-gtk /usr/libexec/xdg-desktop-portal-gtk || missing="$missing xdg-desktop-portal-gtk"
# Screen sharing: PipeWire, whose library sherlock-portal loads when an application shares.
have pipewire /usr/bin/pipewire || missing="$missing pipewire"
have gnome-keyring-daemon /usr/bin/gnome-keyring-daemon || missing="$missing gnome-keyring"
have polkit-kde-authentication-agent-1 /usr/lib/x86_64-linux-gnu/libexec/polkit-kde-authentication-agent-1 ||
	missing="$missing polkit-kde-agent-1"
if [ -n "$missing" ]; then
	echo
	echo "# For the portals, the keyring and the polkit agent of the session:"
	echo "sudo apt install$missing"
fi
