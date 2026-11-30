#!/usr/bin/env bash
# The archiso profile of the SherlockOS install key (ADR 0040, lot S-15), read by mkarchiso.
# distro/image/build.sh copies it, completes pacman.conf and the mirror list, and sets
# SHERLOCKOS_VERSION and SOURCE_DATE_EPOCH (the date of the commit). See docs/image.md.
# shellcheck disable=SC2034 # The variables are read by mkarchiso.

iso_name="sherlockos"
iso_label="SHERLOCKOS_$(date --date="@${SOURCE_DATE_EPOCH:-$(date +%s)}" +%Y%m)"
iso_publisher="SherlockOS <https://github.com/sherlock-kernel/SherlockOS>"
iso_application="SherlockOS install key"
iso_version="${SHERLOCKOS_VERSION:-0.0.0}"
install_dir="sherlock"
buildmodes=('iso')
# UEFI only (ADR 0001); systemd-boot is archiso's loader for the key. The loader of an installed
# system is decided by S-11.
bootmodes=('uefi.systemd-boot')
pacman_conf="pacman.conf"
airootfs_image_type="squashfs"
airootfs_image_tool_options=('-comp' 'zstd' '-Xcompression-level' '15' '-b' '1M')
file_permissions=(
  ["/etc/shadow"]="0:0:400"
  ["/etc/sudoers.d"]="0:0:750"
  ["/etc/sudoers.d/10-wheel"]="0:0:440"
  ["/etc/sudoers.d/49-sherlockos-live"]="0:0:440"
  ["/usr/local/bin/sherlockos-boot-marker"]="0:0:755"
)
