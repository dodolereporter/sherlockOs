# ADR 0063: Drivers by component, not by maker

- Status: proposed (the author validated the principle on 2026-12-03: drivers are detected per
  component, as Windows Update does; this record fixes the shape of the data)
- Date: 2026-12-04
- Lot: H-10 (beta 3)

## Context

Until now `sherlockos-hardware-packages` decided in code: the DMI vendor « ASUSTeK » proposed
`sherlockos-hw-asus`, a few `case` branches on PCI IDs proposed NVIDIA's modules, Broadcom's wl and
Marvell's firmware. A machine is not its maker. An ASUS laptop has a MediaTek Wi-Fi chip, an
NVIDIA card, a keyboard light; a desktop of any maker may have an NVIDIA card, a Wooting
keyboard, a Razer mouse. Windows Update works per component: it reads the hardware IDs of each
device and offers the driver of that one.

Two things already do this well and must not be redone:

- **The kernel's `modules.alias`** maps PCI, USB, ACPI, WMI and DMI aliases to modules, loaded by
  udev. Everything the kernel drives needs nothing from us.
- **fwupd and LVFS** map devices to firmware updates, for the firmware of the machine and its
  peripherals. `fwupd` is in the base (`sherlockos-hardware`); the Updates page of Control Room
  lists what it finds (ADR 0057).

What is left is what lives outside the kernel: packages of Arch's repositories (or of our own)
that a given device or machine wants, as `nvidia-open` for a card from Turing on, `broadcom-wl`
for a few Wi-Fi chips, `asusctl` for ASUS's firmware interface, `openrgb` for a USB keyboard.
Nothing in the system says which package that is.

## Decision

1. **The kernel and fwupd keep their own mappings**, as they are. We do not copy `modules.alias`
   nor LVFS.

2. **A database of our own maps components to out-of-kernel packages.** It is data, not code: the
   files `/usr/share/sherlockos/hardware/rules.d/*.tsv`, shipped by `sherlockos-hardware` (the
   sources are in `distro/packages/sherlockos/hardware/rules.d/`), read in the order of their
   names. One rule per line, four columns separated by a tab, `#` for a comment:

   | Column | Content |
   | --- | --- |
   | match | What the rule matches, below |
   | packages | One or more packages, separated by spaces |
   | reason | Why, in a few words, for the people who read the rules and for `--why` |
   | options | `key`: the install key carries the package, so the installer adds it at once; `unless=PACKAGE`: the rule gives way when another rule proposes that package |

   The match is a kind and its terms, separated by spaces:

   - `pci VENDOR:DEVICE [class=PREFIX]` and `usb VENDOR:DEVICE`: hexadecimal IDs of four digits,
     DEVICE being `*` (any), an ID, a range `LOW-HIGH`, or `ID/MASK` (the bits of the MASK must
     be equal in the device's ID and in `ID`); `class=` is the start of the PCI class, six digits
     in all (`03` any display controller, `0280` a wireless controller);
   - `dmi KEY=GLOB ...`: DMI's `sys_vendor`, `product_name`, `product_family`, `board_vendor`,
     `board_name`, in `/sys/class/dmi/id`; `*` and `?` as a shell glob, case ignored, every term
     must match;
   - `wmi GUID`: a WMI device of the firmware, `/sys/bus/wmi/devices`, the GUID or its start;
   - `acpi ID`: an ACPI device, `/sys/bus/acpi/devices`, before the colon of its instance.

   Every rule that matches proposes its packages, once each, in the order of the files.

3. **Seeded from public sources, each said in its file.** NVIDIA's PCI IDs by generation (Turing,
   Ampere, Ada Lovelace, Blackwell: nouveau's firmware before Turing); Broadcom's wl list (the
   IDs of the Linux driver's documentation); Marvell's Wi-Fi; the USB devices OpenRGB drives, taken
   from the udev rules that OpenRGB generates (`gen-openrgb-rules`, one rule per `vendor:product`,
   the product's name as reason); ASUS by DMI, by its WMI interface and its ACPI hotkey device;
   Framework by DMI (`framework-system`). MSI's `msi-ec` and the Lenovo Legion's tools are not in
   Arch's repositories: no rule proposes them until they are in ours, and the files say so.

4. **Always proposed, never installed without consent.** A rule only names a package. What the
   user sees, and what installs it, are unchanged: the installer step `drivers` adds the packages
   of the rules marked `key` (those the key carries, as before), and a system installed without
   them gets the notification « Des pilotes sont disponibles pour ta machine » and the Updates
   page, with an administrator's password to install (`docs/hardware.md`). A rule without `key`
   (OpenRGB, Framework's tool) is never part of the installation: only proposed afterwards.

5. **The database is published with the packages.** It is part of `sherlockos-hardware`, so a
   system gets new rules by its updates, as it gets the package. Adding a device is a line in a
   file and a line in the test, not a change of code. The key carries the same files for the
   installer.

## Consequences

- `sherlockos-hardware-packages` becomes a small matcher (`sh` and `awk`, no new dependency) over
  the rules. Its outputs stay: no option gives the packages of the key this machine needs, `--all`
  the packages the key carries, `--missing` every proposal not installed. `--why` is new:
  `PACKAGE<TAB>REASON`.
- A machine of any maker with an NVIDIA card or a Razer mouse is served; an ASUS machine is still
  given `sherlockos-hw-asus` (by its DMI, or by its WMI interface when the DMI says otherwise).
- The 1200 or so USB rules of OpenRGB make the file the biggest of the package (about 60 KiB). It
  is regenerated from OpenRGB's rules at each OpenRGB version, by hand, with the generator.
- The proposals grow beyond drivers (tools of a device). The notification names each in French;
  a package without a sentence of its own is named by its name.
- The keyboard light and the charge limit of Control Room (lot H-10, `docs/control-room.md`) are
  the first users of the tools these rules propose.

## What would change our mind

- A rule file that grows past what the shell and awk read quickly (a second or more on a slow
  machine): a compiled index, built with the package.
- Arch or the kernel taking over a tool (the kernel's `asus-armoury` and LED class already cover
  part of `asusctl`): the rule goes with the package that is no longer needed.
- A packages database of its own that Arch's `pacman -F` could replace, to find the package
  providing a device's tool without a hand-kept list.
