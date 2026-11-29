#!/usr/bin/env bash
# Sourced by the boot bench (boot.sh, ovmf-check.sh): the processor model QEMU gives the virtual
# machine under KVM. See "Processor model" in docs/boot-tests.md.

# qemu_cpu: BOOT_CPU when it is set; otherwise `max` when this machine is itself a virtual
# machine (the `hypervisor` flag of /proc/cpuinfo: a runner under Hyper-V or WSL, where `host`
# hands OVMF processor features the nested hypervisor does not honour, and OVMF stops on a general
# protection fault), `host` on bare metal.
qemu_cpu() {
    if [[ -n "${BOOT_CPU:-}" ]]; then
        printf '%s\n' "$BOOT_CPU"
    elif grep -qw hypervisor /proc/cpuinfo 2>/dev/null; then
        printf 'max\n'
    else
        printf 'host\n'
    fi
}
