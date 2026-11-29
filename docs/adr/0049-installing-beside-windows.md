# ADR 0049: Installing beside Windows, NTFS shrunk by ntfsresize

- Status: proposed
- Date: 2026-11-28
- Lot: S-21 (the installer)

## Context

The reference laptops (ASUS ROG Strix G17, Zephyrus G14) come with Windows on their only disk.
SherlockOS must install beside it without losing a file: shrink Windows' partition, put
SherlockOS in the room made, keep Windows starting. A shrink is the one destructive step of
this mode, and Windows can leave its volume in states where shrinking it from Linux loses data:
hibernated (fast startup is a hibernation), marked for a check, encrypted by BitLocker.

## Decision

**The engine shrinks Windows' NTFS volume with `ntfsresize` (ntfsprogs), then its partition, only
after checks that refuse each risky state with its explanation.**

- **Plan.** `layout: { "kind": "beside", "shrink": { "partition", "bytes" } | null }`. Without
  `shrink`, SherlockOS goes into the disk's largest free space. The partition must be one of the
  target disk's; Windows keeps 16 GiB at least.
- **Checks, before anything is written.** BitLocker (`lsblk`'s file system type) is refused:
  suspend it in Windows. `ntfsfix --no-action` tells a hibernated volume (fast startup included)
  and one marked for chkdsk: both refused, with what to do in Windows. Then a dry run of
  `ntfsresize --no-action --size`, which refuses a size below what the files need. The free
  space after the shrink must hold the system's image and 4 GiB.
- **The shrink.** `ntfsresize --size` (the file system first), then `sfdisk -N` with the new size
  rounded up to 1 MiB (the partition keeps its start: nothing of Windows moves), then
  `ntfsresize --info --force` reads the volume again (the shrink marks it for Windows' check at
  its next start, which then runs `chkdsk` once).
- **The EFI partition.** Windows' is shared when it has 64 MiB free (GRUB needs a few); otherwise
  SherlockOS makes its own (512 MiB) at the start of the free space.
- **Boot.** `grub-install` registers « SherlockOS » with the firmware; the disk's fallback path
  stays Windows'. `os-prober` lists the systems started from EFI partitions, and each joins
  GRUB's menu as a chainloader entry (« Windows Boot Manager »).
- **The window** shows the disk before and after, a slider whose least value is Windows' minimum
  (from `ntfsresize --info`) and whose advised value leaves SherlockOS 64 GiB, and the refusals in
  plain words.

## Consequences

- The key carries ntfs-3g, ntfsprogs and os-prober. The shrink is the only destructive step listed by the
  summary in this mode.
- A machine whose firmware variables cannot be written (no UEFI) cannot install beside Windows:
  refused by the check.
- Windows' recovery partition, after its system partition on most laptops, stays where it is:
  the free space lies between them.

## What would change our mind

- A volume `ntfsresize` damages in our tests or on a real machine: shrinking would then be left
  to Windows' own disk manager, the installer using the free space only.
- The kernel's ntfs3 driver gaining a resize that Windows' own tools trust more.
