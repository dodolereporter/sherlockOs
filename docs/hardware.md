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
(`/sys/class/dmi/id/sys_vendor`): `sherlockos-hw-asus` on an ASUS machine. Lot S-23b turns that
list into a notification and an install through pacman, never in silence; the NVIDIA modules of
the kernel set will be proposed the same way when an NVIDIA card is present.

## Drivers proposed after the first boot (lot S-23b)

| Piece | Role |
| --- | --- |
| `sherlockos-hardware-packages` | What the machine needs beyond the image, one package per line: `sherlockos-hw-asus` when the DMI maker is ASUS; `nvidia-open`, `nvidia-open-lts` and `nvidia-utils` (the kernel set, ADR 0042) when a PCI device of NVIDIA (vendor `0x10de`) is a display or 3D controller (class `0x03xx`). `--missing`: only those not installed that the repositories have |
| `/etc/xdg/autostart/sherlockos-hardware.desktop` | Starts `/usr/lib/sherlockos/hardware-offer` in the session |
| `hardware-offer` | When the list is not empty, a notification « Des pilotes sont disponibles pour ton matériel », with « Installer » and « Plus tard »; « Plus tard » stays silent until the list changes (`~/.local/state/sherlockos/hardware-offered`) |
| `hardware-install`, through `pkexec` | « Installer »: an administrator's password (polkit action `org.sherlockos.hardware.install`, asked every time), then `pacman -S --needed` of the list it reads again itself, as root: nothing given by the session is installed |

Nothing is installed in silence. The update engine (lot of the updates) and a section of Control
Room may take over the install later, with the same list: `sherlockos-hardware-packages --missing`
is the interface. `distro/tests/hardware.sh` checks the list on fake machines (the author's two
laptops, QEMU, an NVIDIA audio function alone, a desktop with an NVIDIA card);
`distro/packages/build.sh` runs it.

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
`sherlockos-hardware-packages` proposes for the machine (nothing in QEMU). That a chip actually
works is only seen on the machine.
