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
