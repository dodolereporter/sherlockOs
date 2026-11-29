#!/usr/bin/env bash
# Prepares and cleans the machine of a heavy job of the CI (packages, images, boots), so that the
# author's own runners, which keep their disk from one job to the next, neither fill up nor run
# more heavy jobs than their memory holds (lot Q-80, docs/ci.md). On GitHub's machines, new at
# each job, both commands only say so.
#
#   ci-host.sh prepare    refuses a disk under the floor, waits for a heavy slot of this machine
#   ci-host.sh cleanup    gives the slot back, removes the job's outputs, bounds Docker and caches
#
# Settings of the machine, in the .env file of each runner (docs/ci.md):
#   SHERLOCKOS_CI_HEAVY_SLOTS   heavy jobs at the same time on this machine, 2 by default
#   SHERLOCKOS_CI_MIN_FREE_GB   free space a job needs to start, 15 by default
#   SHERLOCKOS_CI_CACHE_GB      size kept of the pacman and cargo caches of a runner, 3 by default
#   SHERLOCKOS_CI_TARGET_GB     size kept of the cargo target of the packages' build of a runner,
#                               4 by default on a bare machine, 0 in a container; 0 for none: each
#                               build then compiles everything
#   SHERLOCKOS_CI_SLOTS_DIR     folder of the slots' locks, shared by the runners of the machine,
#                               /tmp/sherlockos-ci-slots by default
set -euo pipefail

slots="${SHERLOCKOS_CI_HEAVY_SLOTS:-2}"
min_free="${SHERLOCKOS_CI_MIN_FREE_GB:-15}"
cache_limit="${SHERLOCKOS_CI_CACHE_GB:-3}"
# A runner in a container keeps no cargo target unless told to: the W11-DOCKER runners live in the
# virtual disk of Docker Desktop, on a C: with little free space (lot Q-94).
if [[ -f /.dockerenv ]]; then
    target_limit="${SHERLOCKOS_CI_TARGET_GB:-0}"
else
    target_limit="${SHERLOCKOS_CI_TARGET_GB:-4}"
fi
slots_dir="${SHERLOCKOS_CI_SLOTS_DIR:-/tmp/sherlockos-ci-slots}"
workspace="${GITHUB_WORKSPACE:-$PWD}"
holder="${RUNNER_TEMP:-/tmp}/sherlockos-slot.pid"
arch_cache="${RUNNER_TOOL_CACHE:-$HOME/.cache}/sherlockos-arch"
# The release build of the workspace, kept for the next packages job of this runner (lot Q-94).
cargo_target="${RUNNER_TOOL_CACHE:-$HOME/.cache}/sherlockos-target"
# The base images stay between jobs: an update of either leaves the old one dangling, pruned below.
builder_image=sherlockos-builder:local

say() {
    printf 'ci-host: %s\n' "$*"
}
fail() {
    printf '::error::ci-host: %s\n' "$*"
    exit 1
}
for value in "$slots" "$min_free" "$cache_limit"; do
    [[ "$value" =~ ^[0-9]+$ && "$value" -ge 1 ]] || fail "the settings of the machine must be whole numbers, 1 at least"
done
[[ "$target_limit" =~ ^[0-9]+$ ]] || fail "SHERLOCKOS_CI_TARGET_GB must be a whole number, 0 for no cargo target kept"

# Free space, in GB, of the file system holding $1.
free_gb() {
    df --output=avail -B1G "$1" 2>/dev/null | tail -n 1 | tr -d ' '
}

prepare() {
    local folder free i pid
    for folder in "$workspace" "$(docker info --format '{{.DockerRootDir}}' 2>/dev/null || echo /)"; do
        free="$(free_gb "$folder" || true)"
        [[ "$free" =~ ^[0-9]+$ ]] || continue
        if [[ "$free" -lt "$min_free" ]]; then
            fail "$free GB free under $folder, $min_free needed: free space on this machine (docker system prune, old runs' folders), the job does not start"
        fi
        say "$free GB free under $folder"
    done

    # The caches of this runner, kept between jobs and bounded by cleanup. The build image of
    # the bench stays in Docker: no need to restore its archive.
    {
        printf 'ARCH_CACHE=%s\n' "$arch_cache"
        if [[ "$target_limit" -ge 1 ]]; then
            printf 'ARCH_CARGO_TARGET=%s\n' "$cargo_target"
        fi
        if docker image inspect "$builder_image" >/dev/null 2>&1; then
            printf 'SHERLOCKOS_BUILDER_PRESENT=1\n'
        fi
    } >>"${GITHUB_ENV:-/dev/null}"

    # A slot: one lock file of $slots, held by a process of its own until cleanup, or until the
    # runner ends the job's processes. GitHub's concurrency groups cancel what waits beyond one
    # job, so the waiting is done here.
    # A runner in a container has a /tmp of its own: without a folder shared by the runners of
    # the machine (a volume, docs/ci.md), the slots only count this runner's jobs.
    if [[ -f /.dockerenv && -z "${SHERLOCKOS_CI_SLOTS_DIR:-}" ]]; then
        printf '::warning::ci-host: runner in a container without SHERLOCKOS_CI_SLOTS_DIR: the heavy slots are not shared with the other runners of the machine\n'
    fi
    mkdir -p "$slots_dir"
    chmod 1777 "$slots_dir" 2>/dev/null || true
    while true; do
        for ((i = 1; i <= slots; i++)); do
            if touch "$slots_dir/slot-$i.lock" 2>/dev/null; then
                chmod 666 "$slots_dir/slot-$i.lock" 2>/dev/null || true
            fi
            nohup flock -n -E 75 "$slots_dir/slot-$i.lock" sleep 21600 </dev/null >/dev/null 2>&1 &
            pid=$!
            sleep 1
            if kill -0 "$pid" 2>/dev/null; then
                printf '%s\n' "$pid" >"$holder"
                say "heavy slot $i of $slots taken"
                return 0
            fi
        done
        say "the $slots heavy slots of this machine are taken: waiting"
        sleep 30
    done
}

cleanup() {
    local size
    if [[ -f "$holder" ]]; then
        pkill -P "$(cat "$holder")" 2>/dev/null || true
        kill "$(cat "$holder")" 2>/dev/null || true
        rm -f "$holder"
        say "heavy slot given back"
    fi
    # The outputs of the job; what a container left to root goes through a container.
    rm -rf "$workspace/distro/output" "$workspace/distro/tests/output" 2>/dev/null ||
        docker run --rm --user 0 --entrypoint rm --volume "$workspace/distro:/distro" \
            "$builder_image" -rf /distro/output /distro/tests/output || true
    rm -f "${BUILDER_ARCHIVE:-}" 2>/dev/null || true
    # Docker: the stopped containers, the images no tag names, the build cache over 2 GB. Images
    # in use by the jobs of the other runners are never removed.
    docker container prune --force --filter until=6h >/dev/null 2>&1 || true
    docker image prune --force >/dev/null 2>&1 || true
    docker builder prune --force --max-used-space 2gb >/dev/null 2>&1 ||
        docker builder prune --force --keep-storage 2gb >/dev/null 2>&1 || true
    # The pacman and cargo caches of this runner: the packages not read for 3 days go first, then
    # all of it if that is not enough.
    if [[ -d "$arch_cache" ]]; then
        # du exits 1 on a file it cannot read (left to root by a container): under pipefail the
        # assignment would end cleanup, and fail a job whose work had passed (lot Q-92).
        size="$(du -s -B1G "$arch_cache" 2>/dev/null | cut -f1)" || true
        if [[ "${size:-0}" -gt "$cache_limit" ]]; then
            find "$arch_cache" -type f -atime +3 -delete 2>/dev/null || true
            size="$(du -s -B1G "$arch_cache" 2>/dev/null | cut -f1)" || true
            [[ "${size:-0}" -le "$cache_limit" ]] || rm -rf "$arch_cache" 2>/dev/null || true
        fi
        say "pacman and cargo caches: $(du -sh "$arch_cache" 2>/dev/null | cut -f1 || echo 0) (limit $cache_limit GB)"
    fi
    # The cargo target: whole, or not at all. Over its limit (dependencies updated, a new Rust),
    # it goes, and the next build compiles everything once.
    if [[ -d "$cargo_target" ]]; then
        size="$(du -s -B1G "$cargo_target" 2>/dev/null | cut -f1)" || true
        if [[ "$target_limit" -eq 0 || "${size:-0}" -gt "$target_limit" ]]; then
            rm -rf "$cargo_target" 2>/dev/null || true
            say "cargo target: ${size:-0} GB, over its limit of $target_limit GB: removed"
        else
            say "cargo target: $(du -sh "$cargo_target" 2>/dev/null | cut -f1 || echo 0) (limit $target_limit GB)"
        fi
    fi
    say "$(free_gb "$workspace") GB free after the job"
}

if [[ "${RUNNER_ENVIRONMENT:-}" != self-hosted ]]; then
    say "a new machine of GitHub's: nothing to ${1:-do}"
    exit 0
fi
case "${1:-}" in
    prepare) prepare ;;
    cleanup) cleanup ;;
    *) fail "usage: ci-host.sh prepare | cleanup" ;;
esac
