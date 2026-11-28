# ADR 0043: The network is managed by NetworkManager

- Status: accepted (2026-11-28)
- Date: 2026-11-28
- Lot: S-13 (decision of the author, 2026-11-28)

## Context

The plan left the network service to an ADR of lot S-13. Until then, the install key of lot S-15
brings up a wired network with `systemd-networkd` (ADR 0040). The desktop already speaks to
NetworkManager: the bar's network menu, the network page of Control Room and the settings server
of Sherlock (A-17) read and change Wi-Fi, wired and VPN connections through its D-Bus API
(`org.freedesktop.NetworkManager`). A laptop needs Wi-Fi, roaming between networks, captive
portals and VPNs, which `systemd-networkd` alone does not give to a desktop.

## Decision

SherlockOS uses NetworkManager (Arch's `networkmanager` package) for every network: wired, Wi-Fi,
mobile and VPN. It is enabled in the image and in installed systems; `systemd-networkd` is not
enabled. Control Room and Sherlock keep going through NetworkManager's D-Bus API, never through
its configuration files.

## Consequences

- The install key of S-15 moves from `systemd-networkd` to NetworkManager in lot S-13, which
  also brings the users and the French and AZERTY defaults.
- Wi-Fi needs the firmware of the cards (`linux-firmware`, S-23) on real hardware.
- What NetworkManager does under it (its Wi-Fi backend, DNS through `systemd-resolved` or its own)
  is set by S-13 and written in its doc page, not here.

## What would make us reconsider

- NetworkManager's D-Bus API changes in a way the desktop cannot follow.
- A function the desktop needs is only available elsewhere (for instance `iwd` alone for Wi-Fi).
