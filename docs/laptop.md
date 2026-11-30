# The laptop

Lot S-22: sleep and wake-up, the lid, the function keys, Wi-Fi and Bluetooth after the wake-up,
on the reference laptop (ASUS ROG Strix G17 G713IM: Ryzen 7 4800H with its Radeon, RTX 3060,
MediaTek MT7921 Wi-Fi and Bluetooth, `docs/hardware.md`) and any other. This page says what does
it, what the CI checks, what is left to try on the machine, and what is still missing.

## Who does what

| Function | Done by | Where |
| --- | --- | --- |
| Lid closed | logind puts the machine to sleep (`HandleLidSwitch=suspend`, on battery and plugged in); with another screen or a dock it does not (`HandleLidSwitchDocked=ignore`). The compositor locks the session and turns the screens off in both cases; the lid opened brings them back | `distro/packages/sherlockos/laptop/logind.conf` (package `sherlockos-desktop`), `desktop/compositor/src/input.rs` (lot D-38) |
| Power button | A press: sleep (`HandlePowerKey=suspend`); held: a clean shutdown (`HandlePowerKeyLongPress=poweroff`). Before, logind's default shut the machine down at the first press, without asking | Same file |
| Before the sleep | The compositor holds a `delay` inhibitor of logind: on `PrepareForSleep` it locks the session, turns the screens off, and lets the machine sleep once they are dark (1.5 s at most) | `desktop/compositor/src/triggers.rs`, `power.rs` |
| Sleep key | logind (`HandleSuspendKey=suspend`, its default) | systemd |
| Volume, microphone, screen and keyboard brightness, media keys | The compositor, with its on-screen display: `pactl`, logind's `SetBrightness`, UPower or logind for the keyboard's LED | `docs/media-keys.md` (lots D-35a, D-35d) |
| ASUS keys handled by the kernel | `asus-wmi` changes the keyboard backlight itself and cycles the fan profile (`platform_profile`, which power-profiles-daemon follows) | Linux; `asusctl` for the rest (`sherlockos-hw-asus`, S-23a) |
| Energy profile, battery, screen off after a delay | power-profiles-daemon; Control Room's « Énergie » page | `docs/control-room.md` (lot D-32) |
| NVIDIA card through a sleep | NVIDIA's open modules keep the card's memory by the kernel's suspend notifiers from version 595 on (Arch's `nvidia-utils.install` says so, and disables the old `nvidia-suspend` services): nothing to enable with the set's 620 | `distro/kernels/set` |
| The integrated chip | The compositor renders on the card the firmware booted on (`boot_vga`): the Radeon of the G713IM | `desktop/compositor/src/card.rs` |

The settings of logind live in `/usr/lib/systemd/logind.conf.d/50-sherlockos.conf`: a file of
`/etc/systemd/logind.conf.d/` wins over it, which is where to change them on one machine. logind
reads them at its start: a system updated takes them at its next start.

## The test in the CI

`distro/tests/laptop/guest-sleep.sh` is given to the boot marker of the disk booted through GRUB
(`BOOT_FW_CFG_SCRIPT`, job `image`, `docs/boot-tests.md`), on the login screen:

1. logind's five settings above, as it reads them (`busctl`);
2. `CanSuspend` answers `yes`; the sleep mode is set to `s2idle`, the one of recent laptops;
3. the clock's alarm is set 10 s ahead, then logind is asked to sleep (`Suspend`), as the lid
   and the power button do;
4. the kernel counts one more sleep (`/sys/power/suspend_stats/success`), and the journal of
   `systemd-suspend.service` is printed;
5. after it: the system `running`, no unit failed, greetd active, the network back
   (`nm-online`). The last screenshot of the bench shows the login screen after the wake-up.

The virtual machine has no lid, no battery, no Wi-Fi and no NVIDIA card: the test proves the
path through logind, systemd and the kernel, and that nothing of the system breaks over a sleep,
not that a given chip wakes up.

## On the reference laptop

Nothing below can be tried by the CI. Each line: what to do, what should be seen. The kernel's
log of the whole boot is `journalctl -k -b`; the previous boot's, `journalctl -k -b -1`.

| Check | How | Expected |
| --- | --- | --- |
| Sleep mode | `cat /sys/power/mem_sleep` | The mode in brackets; `[s2idle]` alone on most AMD laptops of 2020 and later |
| Lid | Close it 1 minute on battery, then open it | The machine sleeps (the power light blinks or dims), wakes at the opening on the lock screen, the session as it was |
| Lid, plugged in with a screen | Close it with an HDMI screen plugged in | No sleep; the session locks, a key brings the screens back. See « Missing » |
| Power button | A press, then a press again | Sleep, then the wake-up on the lock screen |
| Deep sleep reached | After a night closed: `sudo cat /sys/kernel/debug/amd_pmc/s0ix_stats` | `Time (in us) in S0i3` not zero; the battery lost a few percent at most |
| NVIDIA after a wake-up | `nvidia-smi`, then 30 s later `cat /sys/bus/pci/devices/0000:01:00.0/power/runtime_status` (the card's address: `lspci -D \| grep -i nvidia`) | The card answers, then `suspended` again |
| Wi-Fi after a wake-up | `nmcli device` within 10 s of the wake-up | `wlan0` (or its name) `connected` |
| Bluetooth after a wake-up | `bluetoothctl show`; a headset paired before | `Powered: yes`; the headset comes back |
| Screen brightness | The brightness keys; `ls /sys/class/backlight` | The pill moves and the screen follows; one backlight listed (`amdgpu_bl*`) |
| Keyboard backlight | Its keys | The light changes level (the kernel does it; the pill may not show) |
| Fan profile key | The key with the fan | `powerprofilesctl get` changes; the bar's quick settings follow |
| Volume and microphone keys | Each key | The pill, the sound |
| Keys that do nothing | `sudo journalctl -k -b \| grep -i 'unknown key'`; `sudo libinput debug-events` while pressing them | Say which key and which code: a key `asus-wmi` does not know needs a `hwdb` entry, one with a keysym the compositor ignores needs the compositor (« Missing ») |

**When Wi-Fi does not come back.** The MT7921 has had wake-up failures with some kernels. The
signs: `mt7921e` lines with `timeout`, `chip reset failed` or `driver own failed` after `PM:
suspend exit`. Nothing is set for it without that proof. The usual fix, to add then in a package
and try: a `systemd-sleep` hook (`/usr/lib/systemd/system-sleep/`) that runs `modprobe -r
mt7921e` on `pre` and `modprobe mt7921e` on `post`. Same for Bluetooth (`btusb`, signs:
`hci0: Execution of wmt command timed out`).

**When the machine wakes up at once, or never.** `journalctl -b -1 -k | grep -iE 'PM:|wake'`,
and `cat /proc/acpi/wakeup`: the device that woke it is named. A wake-up source is disabled by a
udev rule only once it is known.

## Missing

What this lot does not do, left to the lots that own it:

- **The compositor's keys** (desktop): the touchpad's key (`XF86TouchpadToggle`), airplane mode
  (`XF86RFKill`: nothing toggles the radios today), the screens' key (`XF86Display`, Super + P
  does it), the ROG key. Each needs its action in the compositor first.
- **A lid closed with a screen plugged in** (desktop): the compositor turns every screen off and
  locks; macOS keeps the other screen on (« clamshell »).
- **Sleep after inactivity on battery** (desktop, Control Room): the screens go off, the machine
  never sleeps by itself. logind's `IdleAction` needs the compositor to tell logind it is idle
  (`SetIdleHint`), which it does not yet.
- **The NVIDIA card asleep outside games** (lot J-18): its runtime power management, to measure
  on the machine.
- **Hibernation**: no swap on the installed system.

## Systems installed before

The logind file is a package's (`sherlockos-desktop`): an update brings it, without a migration,
and logind reads it at the next start.
