# Hardware

What a real machine needs beyond what QEMU shows (lot S-23a): microcode, firmware, sound,
Bluetooth, power profiles, firmware updates, and the tools of a maker. Nothing here replaces a
try on the machine: the install key is booted on the author's laptop to check each line below.

## The packages

| Package | Content |
| --- | --- |
| `sherlockos-hardware` | `amd-ucode` and `intel-ucode` (loaded first, from the initramfs: `microcode` hook); the firmware of Arch's split packages `linux-firmware-amd`, `-amdgpu`, `-radeon`, `-intel`, `-mediatek`, `-realtek`, `-atheros`, `-broadcom`, `-cirrus`; `sof-firmware` and `alsa-ucm-conf` (sound); `bluez` and `bluez-utils` (Bluetooth, service enabled); `power-profiles-daemon` (enabled); `fwupd` (firmware updates, started when asked); `sherlockos-hardware-packages` |
| `sherlockos-hw-asus` | Proposed on ASUS machines, not in the image: Arch's `asusctl` (keyboard light, fans, charge limit, profiles; its daemon is started by its own udev rule on ASUS machines) and our `supergfxctl` 5.2.7 (graphics modes; MPL-2.0, built from asus-linux.org's sources at that version, `distro/packages/supergfxctl`), its daemon enabled by the package, with a condition that skips it outside an ASUS machine |

**Why the split firmware packages.** The whole `linux-firmware` is about 830 MiB, mostly the
firmware of server network cards (Mellanox, Marvell, QLogic, Netronome) and of phone and
embedded chips (`linux-firmware-qcom`, 210 MiB). The packages above, about 300 MiB, cover the
graphics, Wi-Fi, Bluetooth, wired network and sound chips of laptops and desktops. NVIDIA cards
take their GSP firmware from `nvidia-utils` (ADR 0042), not from `linux-firmware-nvidia`, which is
for nouveau. A machine that needs another one gets it from Arch: `pacman -S linux-firmware-<maker>`.

**What belongs to a maker is proposed, not shipped.** The image carries what most machines need
(the firmware above, microcode, sound, Bluetooth); the packages of a maker are downloaded when
the machine needs them, after the user agrees, as Windows Update does for drivers. Their list
comes from `sherlockos-hardware-packages`, which reads the machine's description of itself
(`/sys/class/dmi/id/sys_vendor`) and its PCI devices: `sherlockos-hw-asus` on an ASUS machine;
`nvidia-open` and `nvidia-open-lts`, the NVIDIA modules of the kernel set for both kernels, which
bring NVIDIA's libraries (`docs/kernels.md`), when a graphics card of NVIDIA is there (PCI vendor
`10de`, display class `03`; not its sound chip, class `04`). A machine with AMD or Intel graphics
alone is never offered them, and no installed system has them otherwise: the disk the installer
writes has the kernels without their NVIDIA modules. NVIDIA's open modules drive the cards from
Turing on (GTX 16, RTX 20 and later). Lot S-23b turns that list into a notification and an install
through pacman, never in silence; until then, `sudo pacman -S $(sherlockos-hardware-packages)`
installs it. `distro/packages/sherlockos/hardware/tests/test-hardware-packages.sh` (`just
test-update`) tries it against fake `/sys` folders: QEMU, an AMD machine, the reference laptop,
an NVIDIA desktop, an NVIDIA sound chip alone.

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
`sherlockos-hardware` depends on `pciutils` and `usbutils`.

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
| ASUS tools | Proposed after the first boot, installed after the user's agreement | `sherlockos-hw-asus` | `sherlockos-hardware-packages` prints it |

### ASUS ROG Strix G17 (G713IM): the author's test machine

| Component | Expected | Package | Check on the machine |
| --- | --- | --- | --- |
| Processor, Ryzen 7 4800H | Microcode updated at boot | `amd-ucode` | `journalctl -k -b \| grep -i microcode` |
| Graphics, Radeon of the Ryzen (Renoir) | `amdgpu` with its firmware, the internal screen | `linux-firmware-amdgpu`, Mesa | `journalctl -k -b \| grep amdgpu` without firmware error; `vulkaninfo --summary` lists RADV |
| Graphics, RTX 3060 Laptop (Ampere) | `nvidia-open` of the kernel set, GSP firmware | `nvidia-open`, `nvidia-utils` (J-10, proposed by S-23b) | `nvidia-smi` sees the card, with each kernel |
| Screen, 17.3 inches | Native mode and refresh rate | The compositor (D-26b) | Control Room's Displays page |
| Wi-Fi, MediaTek MT7921 | `mt7921e` loads its firmware, NetworkManager connects | `linux-firmware-mediatek`, NetworkManager | `nmcli device wifi list` shows the networks |
| Bluetooth, MediaTek MT7921 | `btusb` loads its firmware, `bluetoothd` runs | `linux-firmware-mediatek`, `bluez` | `bluetoothctl show` gives a controller |
| Ethernet, Realtek | `r8169` with its firmware, NetworkManager connects | `linux-firmware-realtek` | `nmcli device` shows it connected |
| Sound, Realtek codec | Speakers and headphones, volume keys | `alsa-ucm-conf`, PipeWire | The speakers play |
| Power, keyboard light, fans | Profiles, charge limit, light | `power-profiles-daemon`, `asusctl` (proposed) | `powerprofilesctl list`; `asusctl -k high` |
| Graphics modes | Integrated, hybrid | `supergfxctl` (proposed) | `supergfxctl -g` |

## The test in QEMU

The boot marker (`docs/image.md`) checks what a virtual machine can show: `amd-ucode` and
`intel-ucode` installed; the firmware files of the author's laptops present
(`amdgpu/gc_11_0_1_*` and `amdgpu/renoir_*`, MT7922 and MT7921 Wi-Fi and Bluetooth,
`cirrus/cs35l41*`, `rtl_nic/rtl8168*`, `intel/sof*`); `bluetooth` and `power-profiles-daemon`
enabled, `power-profiles-daemon` running; `sherlockos-hw-asus` not installed, and what
`sherlockos-hardware-packages` proposes for the machine (nothing in QEMU, and never the NVIDIA
modules without an NVIDIA card). That a chip actually works is only seen on the machine.

## Systems installed before

The packages reach them as dependencies of `sherlockos-desktop`. What the installation writes
reaches them by the migration `0001-hardware` (`docs/updates.md`): the `microcode` hook added to
`/etc/mkinitcpio.conf.d/sherlockos.conf`, then the initramfs of both kernels built again;
`bluetooth.service` and `power-profiles-daemon.service` enabled, unless the user masked them.
The NVIDIA modules (lot J-10) need no migration: `sherlockos-hardware-packages` comes with the
update of `sherlockos-hardware`, and proposes them to such a system as to a new one.
