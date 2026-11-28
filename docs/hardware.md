# Hardware

What a real machine needs beyond what QEMU shows (lot S-23a): microcode, firmware, sound,
Bluetooth, power profiles, firmware updates, and the tools of a maker. Nothing here replaces a
try on the machine: the install key is booted on the author's laptop to check each line below.

## The packages

| Package | Content |
| --- | --- |
| `sherlockos-hardware` | `amd-ucode` and `intel-ucode` (loaded first, from the initramfs: `microcode` hook); the firmware of Arch's split packages `linux-firmware-amd`, `-amdgpu`, `-radeon`, `-intel`, `-mediatek`, `-realtek`, `-atheros`, `-broadcom`, `-cirrus`; `sof-firmware` and `alsa-ucm-conf` (sound); `bluez` and `bluez-utils` (Bluetooth, service enabled); `power-profiles-daemon` (enabled); `fwupd` (firmware updates, started when asked); `sherlockos-hardware-packages` |
| `sherlockos-hw-asus` | Arch's `asusctl` (keyboard light, fans, charge limit, profiles; its daemon is started by its own udev rule on ASUS machines) and our `supergfxctl` 5.2.7 (graphics modes; MPL-2.0, built from asus-linux.org's sources at that version, `distro/packages/supergfxctl`), its daemon enabled with a condition that skips it outside an ASUS machine |

**Why the split firmware packages.** The whole `linux-firmware` is about 830 MiB, mostly the
firmware of server network cards (Mellanox, Marvell, QLogic, Netronome) and of phone and
embedded chips (`linux-firmware-qcom`, 210 MiB). The packages above, about 300 MiB, cover the
graphics, Wi-Fi, Bluetooth, wired network and sound chips of laptops and desktops. NVIDIA cards
take their GSP firmware from `nvidia-utils` (ADR 0042), not from `linux-firmware-nvidia`, which is
for nouveau. A machine that needs another one gets it from Arch: `pacman -S linux-firmware-<maker>`.

**Maker's tools.** `sherlockos-hardware-packages` prints the packages a machine needs beyond the
common ones, from `/sys/class/dmi/id/sys_vendor`: `sherlockos-hw-asus` on an ASUS machine. The
installer (S-21) installs them. The install key carries `sherlockos-hw-asus` for every machine, so
that it works on the author's laptop: outside ASUS, `asusd` is never started (its udev rule) and
`supergfxd` is skipped (`ConditionFirmware=smbios-field(sys_vendor = "ASUSTeK COMPUTER INC.")`).

## The reference laptop: ASUS ROG Zephyrus G14 (2024, GA403)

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

## The test in QEMU

The boot marker (`docs/image.md`) checks what a virtual machine can show: `amd-ucode` and
`intel-ucode` installed; the firmware files of the reference laptop present (`amdgpu/gc_11_0_1_*`,
`mediatek/WIFI_RAM_CODE_MT7922_1.bin*`, `mediatek/BT_RAM_CODE_MT7922_1_1_hdr.bin*`,
`cirrus/cs35l41*`, `intel/sof*`); `bluetooth`, `power-profiles-daemon` and `supergfxd` enabled,
`power-profiles-daemon` running, and `supergfxd` skipped by its condition (QEMU is not an ASUS
machine). That a chip actually works is only seen on the machine.
