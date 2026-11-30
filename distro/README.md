This folder holds the base system of SherlockOS: Arch Linux, with our own programs in our own
pacman repository on top of Arch's, and the image built with archiso (ADR 0040).

| Folder | Content |
| --- | --- |
| `arch/` | The Arch Linux container and the pinned date of the Arch Linux Archive (`docs/packages.md`) |
| `packages/` | The recipes of our packages, the build of the `[sherlockos]` repository and its publication (`docs/packages.md`, `docs/publishing.md`) |
| `kernels/` | The kernel set: Arch's kernels and our NVIDIA modules, locked together (`docs/kernels.md`) |
| `image/` | The archiso profile of the install key and its build (`docs/image.md`) |
| `disk/` | The disk of an installed system: GRUB, btrfs, snapper (`docs/disk.md`) |
| `builder/` | The Debian build container of the boot bench (`docs/build.md`) |
| `tests/` | The QEMU boot bench and its witness image (`docs/boot-tests.md`) |

The lots are listed in `ROADMAP.md`, J5 and J6.
