#!/bin/sh
# Run as root by the boot marker of the disk in the CI (BOOT_FW_CFG_SCRIPT, lot S-22,
# docs/laptop.md): logind's settings of the lid and the power button as sherlockos-desktop sets
# them, then a real sleep asked of logind (s2idle, the mode of recent laptops), woken by the
# clock's alarm, and the system as before it: the sleep counted by the kernel, every unit
# started, the network back, the login screen's service up. Status 0 when all of it holds.
set -u
manager() {
	busctl "$1" org.freedesktop.login1 /org/freedesktop/login1 org.freedesktop.login1.Manager "$2" |
		sed 's/^s "\(.*\)"$/\1/'
}
fail=0
for setting in HandleLidSwitch=suspend HandleLidSwitchExternalPower=suspend \
	HandleLidSwitchDocked=ignore HandlePowerKey=suspend HandlePowerKeyLongPress=poweroff; do
	value=$(manager get-property "${setting%%=*}")
	echo "sleep-test: logind ${setting%%=*}=$value"
	[ "$value" = "${setting#*=}" ] || fail=1
done

can=$(manager call CanSuspend)
echo "sleep-test: CanSuspend $can; /sys/power/state $(cat /sys/power/state)"
[ "$can" = yes ] || exit 1
echo s2idle >/sys/power/mem_sleep || exit 1
echo "sleep-test: mem_sleep $(cat /sys/power/mem_sleep)"
# The sleeps the kernel counts; its log's lines without its counter.
counted() {
	cat /sys/power/suspend_stats/success 2>/dev/null ||
		journalctl -k -b -o cat | grep -c 'PM: suspend exit'
}
before=$(counted)
echo 0 >/sys/class/rtc/rtc0/wakealarm
echo +10 >/sys/class/rtc/rtc0/wakealarm || exit 1
start=$(date +%s)
echo "sleep-test: sleeping, the clock wakes the machine in 10 s"
busctl call org.freedesktop.login1 /org/freedesktop/login1 org.freedesktop.login1.Manager \
	Suspend b false || exit 1
waited=0
while [ "$(counted)" = "$before" ] && [ "$waited" -lt 90 ]; do
	sleep 1
	waited=$((waited + 1))
done
echo "sleep-test: back after $(($(date +%s) - start)) s, sleeps counted $before -> $(counted)"
journalctl -b -o cat -u systemd-suspend.service | sed 's/^/sleep-test: /'
[ "$(counted)" != "$before" ] || exit 1

# The system as before the sleep.
state=$(systemctl is-system-running --wait)
echo "sleep-test: system $state; greetd $(systemctl is-active greetd.service)"
systemctl --failed --no-legend --plain | sed 's/^/sleep-test: failed /'
[ "$state" = running ] || fail=1
[ "$(systemctl is-active greetd.service)" = active ] || fail=1
if nm-online -q -t 60; then
	echo "sleep-test: network $(nmcli -t -f STATE general)"
else
	echo "sleep-test: the network did not come back"
	fail=1
fi
exit "$fail"
