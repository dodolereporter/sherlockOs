This folder holds the base system of SherlockOS: Arch Linux, with our own programs in our own
pacman repository on top of Arch's, and the image built with archiso (ADR 0040).
It contains the Debian build container of the boot bench (`builder/`) and the QEMU boot tests
(`tests/`); the package recipes and the image profile come with lots S-12 and S-15. The lots are
listed in `ROADMAP.md`, J5 and J6.
