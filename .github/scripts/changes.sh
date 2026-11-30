#!/usr/bin/env bash
# Says which heavy parts of the CI a pull request needs, from the files it changes (lots Q-94 and
# Q-140, docs/ci.md): the distribution (ci-distro.yml: packages, image, install) and the boot bench
# (ci-boot.yml). Anything but a pull request needs everything: main builds the image and publishes.
#
#   changes.sh               writes distro=true|false and boot=true|false to $GITHUB_OUTPUT
#                            (stdout without it), for the merge commit checked out (fetch-depth: 2)
#   changes.sh --self-test   its own cases, and the paths of the push of ci-distro.yml and of
#                            ci-boot.yml against its lists
#
# When it cannot tell (no merge commit, git failing), it says true: a heavy job too many, never one
# missing.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# What ends up in the packages and the images, or builds them: the commits of main that change it
# run ci-distro.yml (its `push` paths, checked against this list). `dir/*` is the whole folder.
# The workspace's crates, the vendored ones and the data the recipe ships
# (distro/packages/sherlockos/PKGBUILD): desktop/, sherlock/, third_party/, assets/, TRADEMARKS.md
# (in sherlockos-mascot), docs/design/images/ (Sherlock's still picture, built into the lock
# screen and sherlock-3d); the cargo files; VERSION, read by the packages and the images; the
# justfile, which holds the recipes and the mascot's revision; the CI that builds them.
distro_paths=(
    'distro/*' 'desktop/*' 'sherlock/*' 'third_party/*' 'assets/*' 'TRADEMARKS.md' 'docs/design/images/*'
    'Cargo.toml' 'Cargo.lock' 'rust-toolchain.toml' '.cargo/*' 'VERSION' 'justfile'
    '.github/workflows/ci-distro.yml' '.github/scripts/*'
)
# What a pull request runs the whole distribution for (lot Q-140): the packages' recipes, the boot
# (GRUB, initramfs, encryption, Plymouth), the migrations and the installation, all in distro/;
# the installer and its engine; what the packages transform without the workspace's tests (assets/,
# third_party/'s vendored crates and their watch, the mascot's license); the toolchain; the recipes
# and the CI that build them. The rest of desktop/ and sherlock/, the docs and the cargo files are
# compiled and tested by `verify` and `checks`: main builds their packages and images, and boots
# and installs them before it publishes.
full_paths=(
    'distro/*' 'desktop/installer/*' 'desktop/install-engine/*' 'assets/*' 'third_party/*'
    'TRADEMARKS.md' 'rust-toolchain.toml' '.cargo/*' 'VERSION' 'justfile'
    '.github/workflows/ci-distro.yml' '.github/scripts/*'
)
# What the boot bench is made of: its build image, its scripts and its witness image.
# shellcheck disable=SC2034 # Read through the name reference of matches.
boot_paths=(
    'distro/builder/*' 'distro/tests/*' 'justfile' '.github/workflows/ci-boot.yml' '.github/scripts/*'
)

# matches NAME FILE...: true when one of the files is under the paths of NAME.
matches() {
    local -n paths="$1_paths"
    shift
    local file path
    for file in "$@"; do
        for path in "${paths[@]}"; do
            # shellcheck disable=SC2053 # The path is a pattern on purpose.
            if [[ "$file" == $path ]]; then
                echo true
                return
            fi
        done
    done
    echo false
}

answer() {
    printf 'distro=%s\nboot=%s\n' "$1" "$2" >>"${GITHUB_OUTPUT:-/dev/stdout}"
    printf 'changes: distribution %s, boot bench %s\n' "$1" "$2" >&2
}

self_test() {
    local failed=0 name expected files got
    while IFS='|' read -r name expected files; do
        # shellcheck disable=SC2086 # The files are split on purpose.
        got="$(matches "$name" $files)"
        if [[ "$got" == "$expected" ]]; then
            printf 'ok: %s %s for %s\n' "$name" "$got" "$files"
        else
            printf 'FAILED: %s %s for %s, expected %s\n' "$name" "$got" "$files" "$expected"
            failed=1
        fi
    done <<'EOF'
distro|false|docs/ci.md README.md
distro|false|docs/evidence.md .github/workflows/ci-rust.yml
distro|true|desktop/evidence/src/main.rs
distro|true|docs/ci.md sherlock/sherlockd/src/main.rs
distro|true|distro/packages/sherlockos/PKGBUILD
distro|true|assets/cursors/default.svg
distro|true|third_party/iced_wgpu/src/lib.rs
distro|true|Cargo.lock
distro|true|TRADEMARKS.md
distro|true|.github/scripts/ci-host.sh
distro|false|.github/workflows/ci-boot.yml
distro|false|docs/distro/Cargo.lock
distro|true|docs/design/images/sherlock-neutre.png
distro|false|docs/design/planches/Main.dc.html
full|false|desktop/evidence/src/main.rs sherlock/sherlockd/src/main.rs docs/ci.md
full|false|Cargo.toml Cargo.lock desktop/sherlock-app/Cargo.toml
full|false|docs/design/images/sherlock-neutre.png ROADMAP.md
full|false|.github/workflows/ci-rust.yml
full|true|desktop/bar/src/main.rs distro/packages/sherlockos/PKGBUILD
full|true|distro/update/migrations/0007-example
full|true|distro/packages/sherlockos/plymouth/crypt-prompt.hook
full|true|desktop/install-engine/src/steps.rs
full|true|desktop/installer/src/app.rs
full|true|assets/icons/source/folder.png
full|true|third_party/iced_wgpu/src/lib.rs
full|true|rust-toolchain.toml
full|true|justfile
full|true|.github/workflows/ci-distro.yml
full|true|.github/scripts/changes.sh
boot|false|desktop/evidence/src/main.rs docs/ci.md
boot|false|distro/packages/build.sh
boot|true|distro/tests/boot.sh
boot|true|distro/builder/Dockerfile
boot|true|.github/workflows/ci-boot.yml
EOF
    # Every path of the full run is one that main builds from.
    local path pattern
    for path in "${full_paths[@]}"; do
        if [[ "$(matches distro "$path")" == true ]]; then
            printf 'ok: %s built on main\n' "$path"
        else
            printf 'FAILED: %s is in full_paths, not in distro_paths\n' "$path"
            failed=1
        fi
    done
    # ci-distro.yml filters its runs on main by these same paths: a path missing there would not
    # build main after a change that the pull request built.
    for path in "${distro_paths[@]}"; do
        pattern="${path%\*}"
        [[ "$path" == *\* ]] && pattern="${pattern}**"
        if grep -qxF "      - \"$pattern\"" "$here/../workflows/ci-distro.yml"; then
            printf 'ok: %s in the paths of ci-distro.yml\n' "$pattern"
        else
            printf 'FAILED: %s missing from the paths of ci-distro.yml\n' "$pattern"
            failed=1
        fi
    done
    # ci-boot.yml runs on main only for these paths of the bench (lot Q-141).
    for path in "${boot_paths[@]}"; do
        pattern="${path%\*}"
        [[ "$path" == *\* ]] && pattern="${pattern}**"
        if grep -qxF "      - \"$pattern\"" "$here/../workflows/ci-boot.yml"; then
            printf 'ok: %s in the paths of ci-boot.yml\n' "$pattern"
        else
            printf 'FAILED: %s missing from the paths of ci-boot.yml\n' "$pattern"
            failed=1
        fi
    done
    return "$failed"
}

if [[ "${1:-}" == --self-test ]]; then
    self_test
    exit
fi

if [[ "${GITHUB_EVENT_NAME:-}" != pull_request ]]; then
    answer true true
    exit 0
fi
# The checkout of a pull request is its merge commit into the base: its second parent is the pull
# request's head, and the diff from its first parent is what the merge brings. --no-renames: a file
# moved out of distro/ also counts where it was.
if ! git rev-parse --verify --quiet HEAD^2 >/dev/null ||
    ! files="$(git diff --no-renames --name-only HEAD^1 HEAD)"; then
    printf '::warning::changes: no merge commit to compare, everything runs\n'
    answer true true
    exit 0
fi
printf 'changes: %s\n' "${files:-no file}" >&2
mapfile -t list <<<"$files"
answer "$(matches full "${list[@]}")" "$(matches boot "${list[@]}")"
