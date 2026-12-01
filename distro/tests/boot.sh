#!/usr/bin/env bash
# Boot bench: starts a UEFI disk image in QEMU, without a screen, and tells whether it booted.
# Runs in the build container, where QEMU and OVMF are. How to use it: docs/boot-tests.md.
#
#   boot.sh <image>
#
# Succeeds (code 0) if a BOOT-OK line comes out on the serial port before the timeout, kernel
# messages written in the middle of it aside (see marker.py). Fails (code 1) otherwise, and prints
# the last 50 lines of the serial port. In both cases, a screenshot of the graphical output is
# taken over QMP while QEMU runs. Code 2: wrong usage, missing tool, or log that marker.py cannot
# read.
#
# Environment variables:
#   BOOT_TIMEOUT   seconds given to the boot, 90 by default
#   BOOT_MEMORY    memory of the virtual machine in MiB, 1024 by default
#   BOOT_CPU       processor model under KVM: `host` on bare metal, `max` inside a virtual
#                  machine by default (qemu-cpu.sh)
#   BOOT_KERNEL    a kernel that QEMU starts itself, instead of the boot loader of the image,
#                  with BOOT_INITRD (its initramfs) and BOOT_APPEND (its command line)
#   BOOT_NETWORK   1: a virtio network card behind QEMU's user network (DHCP, DNS, outside
#                  access through the host); none by default
#   BOOT_MARKER    the line waited for, BOOT-OK by default (INSTALL-OK for distro/tests/install.sh)
#   BOOT_FAIL_MARKER  a line that ends the wait at once, as a failure (INSTALL-FAILED); none by
#                  default
#   BOOT_DRIVE     a second disk, after the image, which the system may write (the installer's
#                  target); none by default
#   BOOT_MIRROR    a drive, after BOOT_DRIVE, that the system reads only (the bench's mirror of
#                  the installations from the network, docs/installer.md); none by default
#   BOOT_IMAGE_BUS, BOOT_DRIVE_BUS  how the image and the second disk are plugged, as real
#                  machines' disks (lot S-36): virtio (the default), nvme, ahci (SATA) or usb
#   BOOT_VGA       the graphics card: std (QEMU's standard VGA, the default) or virtio (virtio-gpu)
#   BOOT_FW_CFG    a file the system reads as opt/org.sherlockos/install-plan through QEMU's
#                  fw_cfg (the plan of an automated installation, docs/installer.md)
#   BOOT_VARS      a file of UEFI variables kept between boots (the installer's firmware entry),
#                  made from OVMF's when missing; a throwaway copy by default
#   BOOT_KEYS      keys pressed once BOOT_KEYS_AFTER is in the serial log (QEMU's names, as
#                  "end ret" to start the last entry of GRUB's menu)
#   BOOT_KEYS_DELAY  seconds waited after BOOT_KEYS_AFTER before pressing them; 0 by default
#   BOOT_KEYS_EVERY  seconds after which the keys are pressed again, until the marker (the
#                  passphrase of an encrypted disk, typed in the splash, which may not listen yet);
#                  once by default
#   BOOT_FW_CFG_SCRIPT  a script the boot marker of an installed system runs as root, given as
#                  opt/org.sherlockos/test-script (the upgrade test, docs/updates.md); the bench
#                  does what its `sherlockos-bench: keys <key>... end` and `sherlockos-bench:
#                  screenshot <name> end` lines ask, each once and in order (the user's journey,
#                  docs/user-journey.md)
#   BOOT_SECURE_BOOT  1: OVMF's Secure Boot firmware (SMM), its variables in Setup Mode when
#                  BOOT_VARS is new (the Secure Boot test, docs/secure-boot.md); 0 by default
#   BOOT_TPM       a folder: a TPM2 emulated by swtpm, its state kept there between boots (the
#                  TPM test, docs/secure-boot.md); none by default
#   BOOT_PERSIST   1: the system's writes go to the image (the upgrade test); by default they go
#                  to a throwaway layer
#   BOOT_OUTPUT    folder of the serial log and of the screenshot,
#                  distro/tests/output/boot-<image name> by default
#   BOOT_CAPTURES  seconds between two screenshots taken during the boot, capture-<second>.png in
#                  BOOT_OUTPUT (the boot menu, the splash); 0, the default, takes none. Once the
#                  boot passed, the bench then presses the power button and takes the shutdown's,
#                  shutdown-<second>.png, for 30 s at most
#   BOOT_CAPTURE_ONLY  1: only the screenshots; the bench passes once BOOT_TIMEOUT is over,
#                  without waiting for BOOT-OK (a variant of a disk shown at another size)
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
marker="${BOOT_MARKER:-BOOT-OK}"
timeout="${BOOT_TIMEOUT:-90}"
memory="${BOOT_MEMORY:-1024}"
ovmf_code=/usr/share/OVMF/OVMF_CODE_4M.fd
ovmf_vars=/usr/share/OVMF/OVMF_VARS_4M.fd

usage() {
    printf 'boot: %s\n' "$*" >&2
    exit 2
}

[[ $# -eq 1 ]] || usage "usage: boot.sh <image>"
image="$1"
[[ -f "$image" ]] || usage "image not found: $image"
[[ "$timeout" =~ ^[1-9][0-9]*$ ]] || usage "BOOT_TIMEOUT must be a number of seconds: $timeout"
[[ "$memory" =~ ^[1-9][0-9]*$ ]] || usage "BOOT_MEMORY must be a number of MiB: $memory"
captures="${BOOT_CAPTURES:-0}"
capture_only="${BOOT_CAPTURE_ONLY:-0}"
[[ "$captures" =~ ^[0-9]+$ ]] || usage "BOOT_CAPTURES must be a number of seconds: $captures"
for tool in qemu-system-x86_64 qemu-img python3; do
    command -v "$tool" >/dev/null || usage "$tool not found, run the bench with just test-boot"
done
[[ -r "$ovmf_code" && -r "$ovmf_vars" ]] || usage "OVMF firmware not found in /usr/share/OVMF"

name="$(basename "$image")"
output="${BOOT_OUTPUT:-$here/output/boot-${name%.*}}"
mkdir -p "$output"
log="$output/serial.log"
screenshot="$output/screenshot.png"
rm -f "$log" "$screenshot" "$output"/capture-*.png "$output"/shutdown-*.png
: >"$log"

# A kernel started by QEMU (through the firmware), for a kernel that the menu of the image does not
# start by default.
direct=()
if [[ -n "${BOOT_KERNEL:-}" ]]; then
    [[ -f "$BOOT_KERNEL" && -f "${BOOT_INITRD:-}" ]] || usage "BOOT_KERNEL and BOOT_INITRD must be files"
    direct=(-kernel "$BOOT_KERNEL" -initrd "$BOOT_INITRD" -append "${BOOT_APPEND:-}")
    printf 'boot: kernel %s started by QEMU\n' "$BOOT_KERNEL"
fi

# attach ID FILE FORMAT SNAPSHOT BUS PORT: QEMU's options for a disk plugged as BUS says, in
# `attached` (lot S-36). PORT is its port on q35's own SATA controller (ide.PORT). Both disks of a
# virtual machine may be on USB: the controller is added once.
xhci=()
attach() {
    local id="$1" file="$2" format="$3" snapshot="$4" bus="$5" port="$6"
    local backend="if=none,id=$id,format=$format,file=$file,snapshot=$snapshot"
    case "$bus" in
        virtio) attached=(-drive "if=virtio,format=$format,file=$file,snapshot=$snapshot") ;;
        nvme) attached=(-drive "$backend" -device "nvme,drive=$id,serial=sherlockos-$id") ;;
        ahci) attached=(-drive "$backend" -device "ide-hd,drive=$id,bus=ide.$port") ;;
        usb)
            xhci=(-device "qemu-xhci,id=xhci")
            attached=(-drive "$backend" -device "usb-storage,drive=$id,bus=xhci.0,removable=off")
            ;;
        *) usage "a disk is plugged through virtio, nvme, ahci or usb, not $bus" ;;
    esac
}

# The installer's target: written, unlike the image, and kept after QEMU stops.
drive=()
if [[ -n "${BOOT_DRIVE:-}" ]]; then
    [[ -f "$BOOT_DRIVE" ]] || usage "BOOT_DRIVE must be a file: $BOOT_DRIVE"
    drive_format="$(qemu-img info --output=json "$BOOT_DRIVE" | python3 -I -c 'import json,sys; print(json.load(sys.stdin)["format"])')"
    attach target "$BOOT_DRIVE" "$drive_format" off "${BOOT_DRIVE_BUS:-virtio}" 1
    drive=("${attached[@]}")
fi
if [[ -n "${BOOT_MIRROR:-}" ]]; then
    [[ -f "$BOOT_MIRROR" ]] || usage "BOOT_MIRROR must be a file: $BOOT_MIRROR"
    drive+=(-drive "if=virtio,format=raw,readonly=on,file=$BOOT_MIRROR")
fi
if [[ -n "${BOOT_FW_CFG:-}" ]]; then
    [[ -f "$BOOT_FW_CFG" ]] || usage "BOOT_FW_CFG must be a file: $BOOT_FW_CFG"
    drive+=(-fw_cfg "name=opt/org.sherlockos/install-plan,file=$BOOT_FW_CFG")
fi
if [[ -n "${BOOT_FW_CFG_SCRIPT:-}" ]]; then
    [[ -f "$BOOT_FW_CFG_SCRIPT" ]] || usage "BOOT_FW_CFG_SCRIPT must be a file: $BOOT_FW_CFG_SCRIPT"
    drive+=(-fw_cfg "name=opt/org.sherlockos/test-script,file=$BOOT_FW_CFG_SCRIPT")
fi
layer=on
[[ "${BOOT_PERSIST:-0}" != 1 ]] || layer=off

network=()
if [[ "${BOOT_NETWORK:-0}" == 1 ]]; then
    network=(-nic "user,model=virtio-net-pci")
fi

# The format is read rather than guessed by QEMU, which refuses to write to a guessed raw image.
format="$(qemu-img info --output=json "$image" | python3 -I -c 'import json,sys; print(json.load(sys.stdin)["format"])')"
attach image "$image" "$format" "$layer" "${BOOT_IMAGE_BUS:-virtio}" 0
image_drive=("${attached[@]}")
case "${BOOT_VGA:-std}" in
    std) vga=(-vga std) ;;
    virtio) vga=(-vga none -device virtio-vga) ;;
    *) usage "BOOT_VGA is std or virtio, not $BOOT_VGA" ;;
esac

temp="$(mktemp -d)"
qemu_pid=""
cleanup() {
    if [[ -n "$qemu_pid" ]] && kill -0 "$qemu_pid" 2>/dev/null; then
        python3 -I "$here/qmp.py" "$temp/qmp.sock" quit >/dev/null 2>&1 || kill "$qemu_pid" 2>/dev/null || true
        wait "$qemu_pid" 2>/dev/null || true
    fi
    rm -rf "$temp"
}
trap cleanup EXIT

# Secure Boot (ADR 0059): OVMF's firmware that enforces it, which needs SMM and a secure flash;
# its empty variables are in Setup Mode.
machine=q35
secure=()
if [[ "${BOOT_SECURE_BOOT:-0}" == 1 ]]; then
    ovmf_code=/usr/share/OVMF/OVMF_CODE_4M.secboot.fd
    [[ -f "$ovmf_code" ]] || usage "no $ovmf_code: OVMF without Secure Boot"
    machine=q35,smm=on
    secure=(-global "driver=cfi.pflash01,property=secure,value=on")
fi

tpm=()
if [[ -n "${BOOT_TPM:-}" ]]; then
    mkdir -p "$BOOT_TPM"
    rm -f "$BOOT_TPM/swtpm.sock"
    swtpm socket --tpm2 --tpmstate "dir=$BOOT_TPM" --ctrl "type=unixio,path=$BOOT_TPM/swtpm.sock" \
        --log "file=$BOOT_TPM/swtpm.log" --daemon || usage "swtpm could not start"
    for _ in 1 2 3 4 5 6 7 8 9 10; do [[ -S "$BOOT_TPM/swtpm.sock" ]] && break; sleep 0.5; done
    tpm=(-chardev "socket,id=chrtpm,path=$BOOT_TPM/swtpm.sock" -tpmdev emulator,id=tpm0,chardev=chrtpm
        -device tpm-crb,tpmdev=tpm0)
fi

# The UEFI variables must be writable: a throwaway copy, or the file kept between boots.
vars="$temp/vars.fd"
if [[ -n "${BOOT_VARS:-}" ]]; then
    vars="$BOOT_VARS"
    [[ -f "$vars" ]] || cp "$ovmf_vars" "$vars"
else
    cp "$ovmf_vars" "$vars"
fi

# shellcheck source=distro/tests/qemu-cpu.sh
. "$here/qemu-cpu.sh"
if [[ -r /dev/kvm && -w /dev/kvm ]]; then
    cpu="$(qemu_cpu)"
    acceleration=(-accel kvm -cpu "$cpu")
    printf 'boot: KVM available, processor %s\n' "$cpu"
else
    acceleration=(-accel tcg -cpu max)
    printf 'boot: no KVM, QEMU emulates the processor (slower)\n'
fi

# snapshot=on: the writes of the booted system do not touch the tested image (unless BOOT_PERSIST).
# -no-reboot: a reboot or a crash stops QEMU instead of looping until the timeout.
qemu-system-x86_64 \
    -nodefaults -machine "$machine" "${secure[@]}" "${acceleration[@]}" -smp 2 -m "$memory" \
    -drive "if=pflash,format=raw,unit=0,readonly=on,file=$ovmf_code" \
    -drive "if=pflash,format=raw,unit=1,file=$vars" \
    "${xhci[@]}" "${image_drive[@]}" "${drive[@]}" \
    "${vga[@]}" -display none \
    -chardev "file,id=serial,path=$log" -serial chardev:serial \
    -qmp "unix:$temp/qmp.sock,server=on,wait=off" \
    "${direct[@]}" "${network[@]}" "${tpm[@]}" \
    -no-reboot &
qemu_pid=$!
printf 'boot: %s starts, %s s given for the %s line\n' "$name" "$timeout" "$marker"

# 0: the BOOT-OK line is in the log, 1: not yet. marker.py tolerates kernel messages written in
# the middle of the line, and nothing else. Any other code stops the bench.
marker_seen() {
    local code=0
    python3 -I "$here/marker.py" "$marker" "$log" || code=$?
    if ((code > 1)); then
        printf 'boot: marker.py failed (code %s)\n' "$code" >&2
        exit 2
    fi
    return "$code"
}

# The requests of the script given through fw_cfg, read from the serial port: keys pressed on the
# virtual keyboard, screenshots named by the script. Only complete lines, of plain words, count.
requests_done=0
serve_requests() {
    local requests request kind words
    mapfile -t requests < <(tr -d '\r' <"$log" |
        sed -nE 's/^sherlockos-bench: (keys|screenshot) ([a-z0-9_ -]+) end$/\1 \2/p')
    for request in "${requests[@]:requests_done}"; do
        requests_done=$((requests_done + 1))
        read -r kind words <<<"$request"
        if [[ "$kind" == keys ]]; then
            # shellcheck disable=SC2086 # one argument per key.
            python3 -I "$here/qmp.py" "$temp/qmp.sock" keys $words || true
        else
            python3 -I "$here/qmp.py" "$temp/qmp.sock" screendump "$output/${words// /-}.png" || true
        fi
        printf 'boot: %s %s after %s s\n' "$kind" "$([[ "$kind" == keys ]] && echo pressed || echo "$words")" \
            "$((SECONDS - start))"
    done
}

result=""
keys_at=""
start=$SECONDS
next_capture=0
while [[ -z "$result" ]]; do
    [[ -z "${BOOT_FW_CFG_SCRIPT:-}" ]] || serve_requests
    if ((captures > 0 && SECONDS - start >= next_capture)); then
        python3 -I "$here/qmp.py" "$temp/qmp.sock" screendump \
            "$output/capture-$(printf '%03d' $((SECONDS - start))).png" >/dev/null 2>&1 || true
        next_capture=$((SECONDS - start + captures))
    fi
    if marker_seen; then
        result=passed
    elif ! kill -0 "$qemu_pid" 2>/dev/null; then
        qemu_code=0
        wait "$qemu_pid" || qemu_code=$?
        qemu_pid=""
        # QEMU may have written the line just before stopping: read it one last time.
        if marker_seen; then
            result=passed
        else
            result="QEMU stopped (code $qemu_code) without writing $marker"
        fi
    elif [[ -n "${BOOT_FAIL_MARKER:-}" ]] && grep -qa -- "^$BOOT_FAIL_MARKER" "$log"; then
        result="$BOOT_FAIL_MARKER written"
    elif [[ -n "${BOOT_KEYS:-}" && -z "$keys_at" ]] && grep -qa -- "${BOOT_KEYS_AFTER:-GNU GRUB}" "$log"; then
        # The time the keys are first pressed; then again every BOOT_KEYS_EVERY seconds.
        keys_at=$((SECONDS + ${BOOT_KEYS_DELAY:-0}))
    elif [[ -n "$keys_at" && "$keys_at" != done ]] && ((SECONDS >= keys_at)); then
        # shellcheck disable=SC2086 # one argument per key.
        python3 -I "$here/qmp.py" "$temp/qmp.sock" keys $BOOT_KEYS || true
        printf 'boot: keys pressed after %s s\n' "$((SECONDS - start))"
        if [[ -n "${BOOT_KEYS_EVERY:-}" ]]; then
            keys_at=$((SECONDS + BOOT_KEYS_EVERY))
        else
            keys_at=done
        fi
    elif ((SECONDS - start >= timeout)); then
        if [[ "$capture_only" == 1 ]]; then
            result=captured
        else
            result="no $marker line after $timeout s"
        fi
    else
        sleep 0.5
    fi
done
duration=$((SECONDS - start))

if [[ -n "$qemu_pid" ]]; then
    if python3 -I "$here/qmp.py" "$temp/qmp.sock" screendump "$screenshot"; then
        printf 'boot: screenshot in %s\n' "$screenshot"
    else
        printf 'boot: the screenshot failed\n' >&2
    fi
fi

# The shutdown's screen, through the power button that logind answers.
if [[ "$result" == passed && -n "$qemu_pid" ]] && ((captures > 0)) &&
    python3 -I "$here/qmp.py" "$temp/qmp.sock" system_powerdown; then
    stop=$SECONDS
    while kill -0 "$qemu_pid" 2>/dev/null && ((SECONDS - stop < 30)); do
        python3 -I "$here/qmp.py" "$temp/qmp.sock" screendump \
            "$output/shutdown-$(printf '%03d' $((SECONDS - stop))).png" >/dev/null 2>&1 || true
        sleep 0.5
    done
    printf 'boot: power button pressed, shutdown screenshots in %s\n' "$output"
fi

if [[ "$result" == captured ]]; then
    printf 'boot: %s s of screenshots in %s\n' "$timeout" "$output"
    exit 0
fi

if [[ "$result" == passed ]]; then
    printf 'boot: passed, %s seen after %s s. Serial log: %s\n' "$marker" "$duration" "$log"
    exit 0
fi

printf 'boot: FAILED, %s\n' "$result"
printf 'boot: last 50 lines of the serial port (%s):\n' "$log"
# Without the \r of the serial port nor the escape sequences of the firmware, which garble the
# terminal.
tail -n 50 "$log" | tr -d '\r' | sed -E $'s/\x1b\[[0-9;=?]*[A-Za-z]//g'
exit 1
