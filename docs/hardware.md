# Hardware

What a real machine needs beyond what QEMU shows (lot S-23a): microcode, firmware, sound,
Bluetooth, power profiles, firmware updates, and the tools of a maker. Nothing here replaces a
try on the machine: the install key is booted on the author's laptop to check each line below.

## The packages

| Package | Content |
| --- | --- |
| `sherlockos-hardware` | `amd-ucode` and `intel-ucode` (loaded first, from the initramfs: `microcode` hook); the firmware of Arch's split packages `linux-firmware-amd`, `-amdgpu`, `-radeon`, `-intel`, `-mediatek`, `-realtek`, `-atheros`, `-broadcom`, `-cirrus`, `-ti`, `-other`; `sof-firmware` and `alsa-ucm-conf` (sound); `bluez` and `bluez-utils` (Bluetooth, service enabled); `power-profiles-daemon` (enabled); `fwupd` (firmware updates, started when asked); `sherlockos-hardware-packages` |
| `sherlockos-hw-asus` | Proposed on ASUS machines, not in the image: Arch's `asusctl` (keyboard light, fans, charge limit, profiles; its daemon is started by its own udev rule on ASUS machines) and our `supergfxctl` 5.2.7 (graphics modes; MPL-2.0, built from asus-linux.org's sources at that version, `distro/packages/supergfxctl`), its daemon enabled by the package, with a condition that skips it outside an ASUS machine |

**Why the split firmware packages.** The whole `linux-firmware` is about 830 MiB, mostly the
firmware of server network cards (Mellanox, Marvell, QLogic, Netronome) and of phone and
embedded chips (`linux-firmware-qcom`, 210 MiB). The packages above, about 330 MiB, cover the
graphics, Wi-Fi, Bluetooth, wired network and sound chips of laptops and desktops; `-ti` (6 MiB)
and `-other` (22 MiB) since lot S-32, for the speaker amplifiers of many recent laptops (TI's
TAS2781, Awinic's AW88399), Creative's sound cards, the AIC8800 and Redpine Wi-Fi keys and NXP's
Bluetooth. NVIDIA cards take their GSP firmware from `nvidia-utils` (ADR 0042).

**What Arch has and the image does not carry**, at the date of `distro/arch/snapshot`:

| Package | Size | For | On SherlockOS |
| --- | --- | --- | --- |
| `linux-firmware-nvidia` | 104 MiB | nouveau, NVIDIA cards before Turing | Proposed to those cards (below) |
| `linux-firmware-marvell` | 82 MiB | Marvell's Wi-Fi (`mwifiex`, `mwl8k`, `libertas`: Surface Pro 3 to 7, Surface Book and Laptop 1 and 2), and its server chips | Proposed to Marvell's Wi-Fi on PCI (vendor `11ab` or `1b4b`, class `0280`) or USB (vendor `1286`) |
| `linux-firmware-qcom` | 219 MiB | Snapdragon machines (ARM) | Not proposed: outside the target |
| `-mellanox`, `-nfp`, `-qlogic`, `-liquidio` | | Server network cards | Not proposed |
| `alsa-firmware` | 3 MiB | Old PCI sound cards (Echo, Digigram) | Not proposed |

A machine that needs another one gets it from Arch: `pacman -S linux-firmware-<maker>`.

**NVIDIA's cards before Turing.** NVIDIA's open modules, the only NVIDIA modules Arch has at the
date of the snapshot (`nvidia-open` 620), drive Turing and later (GTX 16, RTX 20 and later, MX450
and later): their PCI device IDs start at `1e00`. Since NVIDIA's driver 590 (December 2025), Arch
no longer has the closed modules: Maxwell, Pascal and Volta cards (GTX 750 to GTX 1080 Ti, MX110
to MX350, Titan V) need the 580 branch, Kepler the 470 one, both only in the AUR
(`nvidia-580xx-dkms`, `nvidia-470xx-dkms`), with their own libraries, which `nvidia-utils` 620
excludes. SherlockOS does not carry them: they would be a second NVIDIA set to build for both
kernels and keep with them, for cards NVIDIA itself stopped. Those cards run on the kernel's
`nouveau` and Mesa, as on any Arch without NVIDIA's driver: nothing to install for the screen (not
tried on such a card by the CI, which has none); `sherlockos-hardware-packages` proposes
`linux-firmware-nvidia`, which nouveau needs to accelerate Maxwell 2, Pascal and Volta. A machine
with an older card and a newer one gets NVIDIA's modules for the newer. What would change this:
users of such cards asking for the gaming performance of NVIDIA's driver; the 580 branch would
then be built in the kernel set (`docs/kernels.md`) as `nvidia-open` is.

**Broadcom's wl.** A few Broadcom Wi-Fi cards run only with Broadcom's closed `wl` driver: BCM4360
and BCM4352 (MacBooks of 2013 to 2015, some Dell and HP laptops), BCM43142, BCM4331, BCM4321/4322,
BCM4311/4312, BCM43227/43228 (PCI vendor `14e4`, devices `4311`, `4312`, `4315`, `4328` to
`432d`, `4331`, `4358`, `4359`, `4360`, `4365`, `43a0`, `43b1`). Arch only has its sources
(`broadcom-wl-dkms`); SherlockOS builds no module on a machine, so the kernel set builds it for
both kernels, as NVIDIA's (`broadcom-wl` and `broadcom-wl-lts`, `docs/kernels.md`), and
`sherlockos-hardware-packages` proposes them to those cards only. `broadcom-wl` keeps the open
drivers that would take the card first (`b43`, `bcma`, `ssb`, `brcmsmac`, `brcmfmac`) out, as
Arch's package does: the other Broadcom cards, which `brcmfmac` and `brcmsmac` run with
`linux-firmware-broadcom`, never get it.

**What belongs to a component is proposed, not shipped.** The image carries what most machines
need (the firmware above, microcode, sound, Bluetooth); the packages of a component are
downloaded when the machine needs them, after the user agrees, as Windows Update does for
drivers. Their list comes from `sherlockos-hardware-packages`, which reads the machine's
description of itself (DMI, ACPI and WMI) and its PCI and USB devices and matches them with the
rules of the next section (ADR 0063): `sherlockos-hw-asus` on an ASUS machine; `nvidia-open` and
`nvidia-open-lts`, the NVIDIA modules of the kernel set for both kernels, which bring NVIDIA's
libraries (`docs/kernels.md`), when a graphics card of NVIDIA from Turing on is there (PCI vendor
`10de`, display class `03`, device `1e00` or above; not its sound chip, class `04`),
`linux-firmware-nvidia` for an older one; `broadcom-wl` and `broadcom-wl-lts`,
`linux-firmware-marvell` for the Wi-Fi cards above; `openrgb` for a USB device it drives;
`framework-system` on a Framework. A machine with AMD or Intel graphics alone is never given
NVIDIA's modules: the system image has the kernels without them.
`distro/packages/sherlockos/hardware/tests/test-hardware-packages.sh` (`just test-update`) tries
the list against fake `/sys` folders: QEMU, an AMD machine, the reference laptop, NVIDIA desktops
of each generation and the edges of their ID ranges, an NVIDIA sound chip alone, Broadcom's and
Marvell's cards, an ASUS machine known by its WMI interface or its ACPI device, a Framework, USB
keyboards and mice OpenRGB drives.

## The rules by component (lot H-10)

The matching is data: `/usr/share/sherlockos/hardware/rules.d/*.tsv`, published in
`sherlockos-hardware` (so a system gets new rules by its updates), the sources in
`distro/packages/sherlockos/hardware/rules.d/`. The kernel's `modules.alias` and fwupd's LVFS
keep doing what they do (modules and firmware updates); the rules only name the packages outside
the kernel. Their format is in ADR 0063: one rule per line, `match`, `packages`, `reason`,
`options`, separated by a tab.

```
pci 10de:2000-25ff class=03      nvidia-open nvidia-open-lts   NVIDIA Ampere (RTX 30)   key
pci 14e4:4358/fffe class=02      broadcom-wl broadcom-wl-lts   Broadcom BCM43227, 43228 key
dmi sys_vendor=ASUSTeK*          sherlockos-hw-asus            ASUS machine (DMI)       key
wmi 97845ED0-4E6D-11DE-8A39-0800200C9A66   sherlockos-hw-asus  asus-wmi in the firmware key
usb 03eb:ff01                    openrgb                       Wooting One (Legacy)
```

| File | Rules | Source |
| --- | --- | --- |
| `10-system.tsv` | ASUS (DMI, WMI, ACPI), Framework | asus-linux.org's and the kernel's identifiers; Framework's DMI |
| `20-nvidia.tsv` | NVIDIA by generation: Turing, Ampere, Ada Lovelace, Blackwell; nouveau's firmware before Turing | NVIDIA's PCI ID ranges |
| `30-broadcom.tsv` | The Wi-Fi cards of Broadcom's wl driver | Broadcom's wl documentation and the kernel's `b43` ID tables |
| `40-marvell.tsv` | Marvell's Wi-Fi on PCI and USB | The kernel's `mwifiex` and `mwl8k` |
| `50-openrgb.tsv` | The 1190 USB devices OpenRGB drives (keyboards, mice, coolers, light bars...) | OpenRGB 1.1's udev rules, by `gen-openrgb-rules` |

A rule marked `key` is carried by the install key (the installer adds it, below); the others,
OpenRGB and Framework's tool, are only proposed once the system is installed. Not proposed
because they are not in Arch's repositories: MSI's `msi-ec`, the Lenovo Legion tools (the kernel
covers the basics of both). `sherlockos-hardware-packages --why` prints each proposal and its
reason, `--missing` the proposals not installed. The keyboard of an ASUS laptop (`ASUS Aura Core`,
driven by `asusd`) never proposes OpenRGB beside the ASUS tools (`unless=`).

To add a device: a line in the right file (or the generator for OpenRGB's), a line in the test.
`gen-openrgb-rules 60-openrgb.rules > rules.d/50-openrgb.tsv` regenerates the last file from the
udev rules of a new OpenRGB (the package's, in `usr/lib/udev/rules.d`).

## Running a program on the dedicated card (ADR 0062, lot J-22)

`sherlockos-gpu-run <program> [arguments]` is SherlockOS's `prime-run`. It reads the machine's
cards from `/sys/class/drm` (`sherlock_ui::gpu::dedicated`, never `lspci`, which would wake the
card) and starts the program with the offload variables of the card that does not drive the screen:

| Card | Variables |
| --- | --- |
| Bound to `nvidia` | `__NV_PRIME_RENDER_OFFLOAD=1`, `__VK_LAYER_NV_optimus=NVIDIA_only`, `__GLX_VENDOR_LIBRARY_NAME=nvidia` |
| Another one (`amdgpu`, `i915`, `nouveau`…) | `DRI_PRIME=1` |
| None (a single card, or no card that is clearly the screen's) | nothing: the program starts unchanged |

With a dedicated card it also removes what the shell's renderer choice sets (ADR 0018):
`VK_DRIVER_FILES`, `VK_ICD_FILENAMES`, `WGPU_BACKEND`, `WGPU_POWER_PREF`, `ICED_BACKEND`, so that
the Vulkan loader sees every driver. The program replaces `sherlockos-gpu-run` (`exec`); without
a program it says its usage and exits with 2, and 127 or 126 when the program cannot be started.
The Applications view and the dock offer « Lancer avec la carte graphique dédiée » on a machine
with a dedicated card, and an entry with `PrefersNonDefaultGPU=true` starts that way by itself.

## The battery's charge limit (lot H-10)

Where the firmware exposes `charge_control_end_threshold` (most ASUS, Lenovo, Framework and
Dell laptops with a recent kernel), Control Room's « Énergie » page offers 60 %, 80 % and
100 %. `sherlockos-hardware` ships `/usr/lib/sherlockos/sherlockos-charge-limit` (20 to 100,
written into every battery that has the file), its polkit action `org.sherlockos.charge-limit`
and `sherlockos-charge-limit.service`, which writes the kept value again at each start and does
nothing until the user chose a limit. On an ASUS machine `asusd` (`asusctl battery limit`) is
asked first and keeps its own value, so the two never fight. No migration: nothing is set until
the user picks a limit.

## The drivers of the machine (lot S-23b)

**At the installation.** The installer installs what `sherlockos-hardware-packages` names for the
machine, from the key, without a network: its step `drivers` (`docs/installer.md`). The disk's
build (`distro/disk/drivers.sh`) lists, for each package the script may name (`--all`), the files
pacman needs to install it on the system the installer writes, and the key carries them in
`/usr/share/sherlockos/installer/drivers` (`nvidia-utils` makes most of their 300 MiB or so). The
files are copied into the new system's pacman cache, then `pacman -U --needed` installs them in
it, before its initramfs is built. A machine without an NVIDIA card or a known maker gets
nothing: the CI's virtual machine, whose boot marker checks it after the installation. The step
never stops the installation: when the key lacks a package or pacman fails, the journal says it,
the system starts on its other chip, and the notification below proposes them.

**On a system installed without them** (from the first beta, or a card added since):
`sherlockos-hardware-offer`, started with the session (`/etc/xdg/autostart`, never on the key),
says « Des pilotes sont disponibles pour ta machine », naming the NVIDIA driver, nouveau's
firmware, Broadcom's driver, Marvell's firmware, ASUS's tools, OpenRGB or Framework's tool, with
« Installer » and « Plus tard ». « Plus tard » stays silent until the list changes
(`~/.local/state/sherlockos/hardware-offered`). « Installer » runs
`pkexec /usr/lib/sherlockos/sherlockos-hardware-install`: an administrator's password (polkit
action `org.sherlockos.hardware.install`), then `pacman -S --needed` of the list it reads again
itself, as root (`--missing`: not installed, in pacman's databases); snap-pac takes a snapshot
before and after. It refuses (status 3, « Mets d'abord SherlockOS à jour ») when a kernel would
come with them, pacman's databases being newer than the system: the update comes first. No
migration installs them: a driver of the graphics card is not changed without the user.

**What stays as it was.** The kernels and their modules move together afterwards:
`sherlockos-update` holds an update whose kernel would arrive without its module (`docs/updates.md`,
status 20), the same on a system that got the modules from the key. On the hybrid laptop, the
screen stays on the integrated chip: the compositor drives the card the firmware booted on
(`boot_vga`, `desktop/compositor/src/card.rs`), and `supergfxd` (in `sherlockos-hw-asus`) keeps
the mode it finds, hybrid by default. `distro/packages/sherlockos/hardware/tests/test-hardware-offer.sh`
tries the notification and the helper with their programs stood in for; a test of the engine
(`cargo test -p install-engine`) runs the real script on a fake `/sys` of the reference laptop,
whose files would be installed, and of QEMU, whose would not.

## Devices without a driver, and the hardware report (lot S-35)

`sherlockos-hardware unbound` lists the devices of a kind that needs a driver and has none: the
PCI devices of storage (`01`), network (`02`), display (`03`), multimedia (`04`), USB controllers
(`0c03`), wireless (`0d`) and SD readers (`0805`) without a driver bound in `/sys`; the USB devices
with an interface of audio, network, storage, video or Bluetooth left without one. A host bridge
or a sensor without a driver is usual and not listed, nor the USB devices of their maker's own
class (`ff`), which programs often drive themselves (fingerprint readers through libfprint).

`sherlockos-hardware-notify`, started with the session (`/etc/xdg/autostart`, never on the key),
says « Certains appareils n'ont pas de pilote », naming each by its kind and its PCI or USB ID (« ta
carte Wi-Fi (14e4:43a0) »), once for the same list (`~/.local/state/sherlockos/hardware-unbound`).
« Enregistrer le rapport » writes `sherlockos-hardware report` into `~/Documents/rapport-materiel.txt`,
to join to an issue.

`sherlockos-hardware report` prints, in one go: the system's version, the kernel, UEFI or BIOS;
the machine, its board and its firmware as DMI names them; the processor and the memory; `lspci
-nnk` (each PCI device with its IDs and driver); `lsusb` and `lsusb -t`; the devices without a
driver; the firmware files the kernel asked for and did not find this boot (`journalctl -k -b`,
« Direct firmware load for … failed »; some are optional, a driver trying several versions); the
packages `sherlockos-hardware-packages` names, installed or not; the disks (`lsblk`: name,
transport, model, size); the network cards and their drivers. Nothing personal: no name of the
computer or the user, no serial number (DMI's are root's anyway), no MAC or IP address.
`sherlockos-hardware` depends on `pciutils` and `usbutils`. Both come with the update of `sherlockos-hardware` to
systems installed before: no migration, nothing written outside the package.

`distro/packages/sherlockos/hardware/tests/test-hardware-report.sh` (`just test-update`) tries both
on a fake `/sys` and kernel log: a MacBook's Broadcom Wi-Fi, an SD reader and Bluetooth without a
driver are listed, not a host bridge, an SMBus, a keyboard or a fingerprint reader; the report has
each section and neither the serial number, the MAC address nor the computer's name; the
notification names the devices, stays silent for the same list and on the key, and saves the
report when asked.

## The author's laptops

### ASUS ROG Zephyrus G14 (2024, GA403)

| Component | Expected | Package | Check on the machine |
| --- | --- | --- | --- |
| Processor, Ryzen 9 8945HS | Microcode updated at boot | `amd-ucode` | `journalctl -k -b \| grep -i microcode` names an update or the current revision |
| Graphics, Radeon 780M (renders the desktop) | `amdgpu` with its firmware, the internal screen | `linux-firmware-amdgpu`, Mesa | `journalctl -k -b \| grep amdgpu` without firmware error; `vulkaninfo --summary` lists RADV |
| Graphics, RTX 40 (Ada), wired to HDMI | `nvidia-open` of the kernel set, GSP firmware | `nvidia-open`, `nvidia-utils` (J-10) | `nvidia-smi` sees the card, with each kernel |
| Screen, OLED 2880 × 1800, 120 Hz | Native mode and 120 Hz | The compositor (D-26b) | Control Room's Displays page offers 120 Hz |
| Wi-Fi, MediaTek MT7922 | `mt7921e` loads its firmware, NetworkManager connects | `linux-firmware-mediatek`, NetworkManager | `nmcli device wifi list` shows the networks |
| Bluetooth, MediaTek MT7922 | `btusb` loads its firmware, `bluetoothd` runs | `linux-firmware-mediatek`, `bluez` | `bluetoothctl show` gives a controller; a headset pairs |
| Sound, Realtek codec and Cirrus CS35L41 amplifiers | Speakers and headphones, volume keys | `linux-firmware-cirrus`, `alsa-ucm-conf`, PipeWire | `journalctl -k -b \| grep cs35l41` without firmware error; the speakers play |
| Power | Profiles (quiet, balanced, performance), charge limit | `power-profiles-daemon`, `asusctl` | `powerprofilesctl list`; `asusctl -c 80` limits the charge |
| Graphics modes | Integrated, hybrid, dedicated | `supergfxctl` | `supergfxctl -g` gives the mode, `supergfxctl -m Integrated` switches |
| Keyboard light, fans | Levels, fan curves | `asusctl` | `asusctl -k high`; `asusctl fan-curve -g` |
| Firmware updates | The machine's firmware listed | `fwupd` | `fwupdmgr get-devices` |
| ASUS tools | Installed by the installer from the key | `sherlockos-hw-asus` | `pacman -Q sherlockos-hw-asus`; `sherlockos-hardware-packages` prints it |

### ASUS ROG Strix G17 (G713IM): the author's test machine

| Component | Expected | Package | Check on the machine |
| --- | --- | --- | --- |
| Processor, Ryzen 7 4800H | Microcode updated at boot | `amd-ucode` | `journalctl -k -b \| grep -i microcode` |
| Graphics, Radeon of the Ryzen (Renoir) | `amdgpu` with its firmware, the internal screen | `linux-firmware-amdgpu`, Mesa | `journalctl -k -b \| grep amdgpu` without firmware error; `vulkaninfo --summary` lists RADV |
| Graphics, RTX 3060 Laptop (Ampere) | `nvidia-open` of the kernel set, GSP firmware | `nvidia-open`, `nvidia-utils` (J-10, installed by the installer, S-23b) | `nvidia-smi` sees the card, with each kernel; `journalctl -k -b \| grep -i nvidia` without error; the screen stays on the Radeon |
| Screen, 17.3 inches | Native mode and refresh rate | The compositor (D-26b) | Control Room's Displays page |
| Wi-Fi, MediaTek MT7921 | `mt7921e` loads its firmware, NetworkManager connects | `linux-firmware-mediatek`, NetworkManager | `nmcli device wifi list` shows the networks |
| Bluetooth, MediaTek MT7921 | `btusb` loads its firmware, `bluetoothd` runs | `linux-firmware-mediatek`, `bluez` | `bluetoothctl show` gives a controller |
| Ethernet, Realtek | `r8169` with its firmware, NetworkManager connects | `linux-firmware-realtek` | `nmcli device` shows it connected |
| Sound, Realtek codec | Speakers and headphones, volume keys | `alsa-ucm-conf`, PipeWire | The speakers play |
| Power, keyboard light, fans | Profiles, charge limit, light | `power-profiles-daemon`, `asusctl` (installed by the installer) | `powerprofilesctl list`; `asusctl -k high` |
| Graphics modes | Integrated, hybrid | `supergfxctl` (installed by the installer) | `supergfxctl -g` says Hybrid |

## The test in QEMU

The boot marker (`docs/image.md`) checks what a virtual machine can show: `amd-ucode` and
`intel-ucode` installed; the firmware files of the author's laptops present
(`amdgpu/gc_11_0_1_*` and `amdgpu/renoir_*`, MT7922 and MT7921 Wi-Fi and Bluetooth,
`cirrus/cs35l41*`, `rtl_nic/rtl8168*`, `intel/sof*`); `bluetooth` and `power-profiles-daemon`
enabled, `power-profiles-daemon` running; `sherlockos-hw-asus` not installed, and what
`sherlockos-hardware-packages` proposes for the machine (nothing in QEMU, and never the NVIDIA
modules without an NVIDIA card); on the key, the files of each driver the installer may add; on an
installed system without an NVIDIA card, none of NVIDIA's packages. That a chip actually works is only seen on the machine.

## Systems installed before

The packages reached them as dependencies of `sherlockos-desktop`, now of `sherlockos-base` (ADR 0060). What the installation writes
reaches them by the migration `0001-hardware` (`docs/updates.md`): the `microcode` hook added to
`/etc/mkinitcpio.conf.d/sherlockos.conf`, then the initramfs of both kernels built again;
`bluetooth.service` and `power-profiles-daemon.service` enabled, unless the user masked them.
The drivers of the machine (lot S-23b) need no migration: `sherlockos-hardware-offer` comes with
the update of `sherlockos-hardware`, and proposes them at the next session.
