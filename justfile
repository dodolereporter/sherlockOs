set shell := ["bash", "-euo", "pipefail", "-c"]

# Lists the recipes
default:
    @just --list

# Format, language, clippy and tests: what the CI requires
verify: checks test

# Format, language, clippy, and sherlock-ui without iced: the CI's first job
checks: fmt-check check-language lint check-tokens

# Checks the format without changing anything
fmt-check:
    cargo fmt --all -- --check

# Applies the format
fmt:
    cargo fmt --all

# Clippy on the whole workspace, warnings refused
lint:
    cargo clippy --workspace --all-targets --all-features -- -D warnings

# sherlock-ui as the compositor and the configuration crates take it, without its `iced`
# feature: `lint` builds it with every feature, and missed a token that needed one (lot Q-53)
check-tokens:
    cargo check -p sherlock-ui --no-default-features --lib

# Runs every test of the workspace
test:
    cargo test --workspace --all-features

# The tests as the CI runs them: cargo-nextest, a process per test, the binaries side by side, then the doc tests (docs/ci.md)
test-ci:
    cargo nextest run --workspace --all-features --profile ci
    cargo test --workspace --all-features --doc

# Compares the captures the tests just wrote with desktop/visual-check/references, within a tolerance: the CI's visual tests, after test-ci (lot Q-05, docs/ci.md)
check-screenshots:
    cargo run -q -p visual-check -- check

# Runs the tests that write the captures, a process each as the CI does (needs cargo-nextest), then compares them with their references
test-visual:
    cargo nextest run --profile ci -p bar -p dock -p launcher -p control-room -p evidence -p terminal
    cargo run -q -p visual-check -- check

# The current captures become the references: every one, or those named (a new one is added); --captures <folder> takes them from the CI's artifact
accept-screenshots *args:
    cargo run -q -p visual-check -- accept {{args}}

# Builds the whole workspace
build:
    cargo build --workspace

# Generates the wallpaper variants (PNG at 1080p, 1440p and 2160p, dithered) from their originals
wallpapers output="target/wallpapers":
    cargo run --release -p desktop-config --features variants --bin wallpaper-variants -- assets/wallpapers {{ quote(output) }}

# Revision of the public repository dodolereporter/sherlock that holds the mascot's model, and the SHA-256 of its sherlock.glb (ADR 0024)
mascot_revision := "68bae98d0fbe1184dd7e0fdd9d933afdc07ff805"
mascot_sha256 := "a50ec91a1801557333d94920f47c78537a854d5c1659431915b0f2f849ac9229"

# Downloads the mascot's 3D model at the pinned revision and checks its SHA-256, with its seasonal outfits of assets/mascot/seasons.sha256 in seasons/ next to it (lot M-02); they are not in this repository
mascot output="":
    #!/usr/bin/env bash
    set -euo pipefail
    output={{ quote(output) }}
    if [[ -z "$output" ]]; then
        output="${XDG_DATA_HOME:-$HOME/.local/share}/sherlockos/mascot/sherlock.glb"
    fi
    # Downloads $2 of the model's repository to $3, unless it is there with the SHA-256 $1.
    fetch() {
        local sha="$1" path="$2" file="$3" partial
        if [[ -f "$file" ]] && echo "$sha  $file" | sha256sum --check --status; then
            echo "already there: $file"
            return
        fi
        mkdir -p "$(dirname "$file")"
        partial=$(mktemp "$file.XXXXXX")
        curl --fail --silent --show-error --location --retry 3 --output "$partial" \
            "https://raw.githubusercontent.com/dodolereporter/sherlock/{{ mascot_revision }}/$path" ||
            { rm -f "$partial"; exit 1; }
        echo "$sha  $partial" | sha256sum --check --quiet || { rm -f "$partial"; exit 1; }
        chmod 644 "$partial"
        mv "$partial" "$file"
        echo "downloaded: $file"
    }
    fetch "{{ mascot_sha256 }}" sherlock.glb "$output"
    while read -r sha name; do
        fetch "$sha" "saisons/$name" "$(dirname "$output")/seasons/$name"
    done < assets/mascot/seasons.sha256

# Generates the cursor themes sherlockos and sherlockos-light from the SVGs of assets/cursors
cursors output="target/cursors":
    cargo run --release -p cursor-theme --features render -- build assets/cursors {{ quote(output) }}

# Makes SherlockOS's icon theme from the pictures of assets/icons/source (lot UI-13), in target/icons/sherlockos: it is not committed, the package makes it too (lot UI-13d)
icons source="assets/icons/source" output="target/icons/sherlockos":
    cargo run --release -p icon-theme --features render --bin icon-sizes -- {{ quote(source) }} {{ quote(output) }}

# Writes the SHA-256 of the pixels of every source of the icon theme (assets/icons/source/pixels.txt), after a source is added or changed; a test checks it
icons-manifest source="assets/icons/source":
    cargo run --release -q -p icon-theme --features render --bin icon-sizes -- manifest {{ quote(source) }} > {{ quote(source) }}/pixels.txt

# Reduces the picture icons of sherlock-ui (desktop/sherlock-ui/icons/interface/<name>.png) to the sides it builds in, after a source is added or changed (lot E-20b); a test checks them
icons-interface folder="desktop/sherlock-ui/icons/interface":
    cargo run --release -q -p icon-theme --features render --bin icon-sizes -- interface {{ quote(folder) }}

# Draws the board of every cursor, dark and light, for docs/cursor.md
cursor-board output="docs/cursor/board.png":
    cargo run --release -p cursor-theme --features render -- board assets/cursors {{ quote(output) }}

# Builds the session (compositor, bar, dock) and the cursor themes, then prints the sudo commands that install them for the login screen, without running them
install-session: cursors icons
    cargo build --release -p compositor -p bar -p dock -p launcher -p clipboard-panel -p notifications -p evidence -p lock -p apps -p control-room -p autostart -p portal -p sherlockd -p sherlock-app -p sherlock-conversations
    desktop/compositor/session/install.sh "$PWD"

# Builds the compositor and the login screen, then prints the sudo commands that make it the display manager (greetd, ADR 0026) and those that go back to SDDM, without running them
install-greeter:
    cargo build --release -p compositor -p greeter
    desktop/greeter/install.sh "$PWD"

# Installs Evidence for the user, without root: its binary in ~/.local/bin, its desktop entry, which the dock pins and the launcher lists, and its icon
install-evidence:
    #!/usr/bin/env bash
    set -euo pipefail
    cargo build --release -p evidence
    exe="$HOME/.local/bin/evidence"
    install -D -m 755 "${CARGO_TARGET_DIR:-target}/release/evidence" "$exe"
    # Exec quoted as the desktop entry specification wants: \ " ` $ escaped inside the quotes,
    # then every backslash doubled by the string escape, and % doubled.
    quoted=$(printf '%s' "$exe" | sed -e 's/[\\"`$]/\\&/g' -e 's/\\/\\\\/g' -e 's/%/%%/g')
    entry=$(while IFS= read -r line; do
        case "$line" in
            "Exec=evidence "*) printf 'Exec="%s" %s\n' "$quoted" "${line#Exec=evidence }" ;;
            *) printf '%s\n' "$line" ;;
        esac
    done < desktop/evidence/evidence.desktop)
    printf '%s\n' "$entry" | install -D -m 644 /dev/stdin "${XDG_DATA_HOME:-$HOME/.local/share}/applications/evidence.desktop"
    # Its icon in the user's hicolor theme, at each size of desktop/sherlock-ui/icons/hicolor.
    theme=desktop/sherlock-ui/icons/hicolor
    for file in "$theme"/*/apps/evidence.*; do
        install -D -m 644 "$file" "${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/${file#"$theme"/}"
    done

# Installs Control Room for the user, without root: its binary in ~/.local/bin, its desktop entry and its icon
install-control-room:
    #!/usr/bin/env bash
    set -euo pipefail
    cargo build --release -p control-room
    exe="$HOME/.local/bin/control-room"
    install -D -m 755 "${CARGO_TARGET_DIR:-target}/release/control-room" "$exe"
    # Exec quoted as the desktop entry specification wants, as for Evidence.
    quoted=$(printf '%s' "$exe" | sed -e 's/[\\"`$]/\\&/g' -e 's/\\/\\\\/g' -e 's/%/%%/g')
    sed "s|^Exec=control-room$|Exec=\"$quoted\"|" desktop/control-room/control-room.desktop \
        | install -D -m 644 /dev/stdin "${XDG_DATA_HOME:-$HOME/.local/share}/applications/control-room.desktop"
    theme=desktop/sherlock-ui/icons/hicolor
    for file in "$theme"/*/apps/control-room.*; do
        install -D -m 644 "$file" "${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/${file#"$theme"/}"
    done

# Writes the GTK, Qt and KDE themes under a folder laid out like a home folder, to look at them; overwrites nothing unless `force` is `--force`
themes output="target/themes" force="":
    cargo run -p toolkit-theme -- generate {{ force }} {{ quote(output) }}

# Installs the colors of the desktop for GTK, Qt and KDE applications, without root: every file it replaces is kept as <name>.bak-<date>
install-themes:
    cargo build --release -p toolkit-theme
    "${CARGO_TARGET_DIR:-target}/release/toolkit-theme" install

# Takes away what install-themes installed and puts the backups back
uninstall-themes:
    cargo build --release -p toolkit-theme
    "${CARGO_TARGET_DIR:-target}/release/toolkit-theme" uninstall

# Reports French left in development text (ADR 0017), after the checker's own test cases
check-language *paths:
    python3 distro/tests/check-language.py --self-test
    python3 distro/tests/check-language.py {{ paths }}

# Builds the image of the build container of the distribution
# Our patches of a crate vendored in third_party/: diff -ru between the published crate of the
# vendored version and our folder (lot Q-85, docs/third-party.md).
third-party-diff crate:
    python3 -I third_party/watch.py diff {{crate}}

builder:
    distro/builder/builder.sh build

# Runs a command in the build container, repository mounted on /repo (bash without a command)
[positional-arguments]
in-builder *command:
    @distro/builder/builder.sh run "$@"

# Tests the build container: tools, user, source cache, exit codes
test-builder:
    JUST='{{ just_executable() }}' distro/builder/test.sh quick

# Builds the image twice without cache and compares the package versions (slow)
test-builder-repro:
    distro/builder/test.sh repro

# Parallel compile jobs for the witness kernel: every processor, unless WITNESS_JOBS is set
kernel_jobs := env("WITNESS_JOBS", num_cpus())

# Builds the witness image of the boot bench in the container: ok (writes BOOT-OK) or silent
witness variant="ok":
    distro/builder/builder.sh run env WITNESS_JOBS={{ kernel_jobs }} distro/tests/witness/build.sh {{ quote(variant) }}

# Boots a UEFI disk image in QEMU and waits for BOOT-OK (without argument: the witness image, built first)
test-boot image="distro/tests/output/witness.img":
    if [[ {{ quote(image) }} == distro/tests/output/witness.img ]]; then {{ quote(just_executable()) }} witness ok; fi
    distro/builder/builder.sh run env BOOT_TIMEOUT="${BOOT_TIMEOUT:-90}" BOOT_MEMORY="${BOOT_MEMORY:-1024}" BOOT_OUTPUT="${BOOT_OUTPUT:-}" BOOT_KERNEL="${BOOT_KERNEL:-}" BOOT_INITRD="${BOOT_INITRD:-}" BOOT_APPEND="${BOOT_APPEND:-}" BOOT_NETWORK="${BOOT_NETWORK:-0}" BOOT_CPU="${BOOT_CPU:-}" BOOT_CAPTURES="${BOOT_CAPTURES:-0}" BOOT_CAPTURE_ONLY="${BOOT_CAPTURE_ONLY:-0}" distro/tests/boot.sh {{ quote(image) }}

# The installation test in the build container, its settings from the environment (docs/installer.md).
# Called by the recipes below rather than through just itself: the CI's just may be replaced on
# the machine while a job runs, and the path of the running one then no longer exists.
install_test := 'distro/builder/builder.sh run env BOOT_TIMEOUT="${BOOT_TIMEOUT:-240}" BOOT_MEMORY="${BOOT_MEMORY:-3072}" INSTALL_TIMEOUT="${INSTALL_TIMEOUT:-1800}" INSTALL_MIRROR="${INSTALL_MIRROR:-}" INSTALL_OUTPUT="${INSTALL_OUTPUT:-}" INSTALL_DISK="${INSTALL_DISK:-}" INSTALL_PASSPHRASE="${INSTALL_PASSPHRASE:-}" INSTALL_BUS="${INSTALL_BUS:-}" INSTALL_VGA="${INSTALL_VGA:-}" distro/tests/install.sh'

# The bench's mirror: this run's repository and Arch's packages of the disk behind an index of a throwaway key, distro/tests/output/upgrade/drive.img (docs/installer.md)
test-mirror:
    distro/arch/container.sh distro/tests/upgrade/prepare.sh

# Installs the key's system on a blank virtual disk from a plan (erase.json by default), then boots that disk; with INSTALL_MIRROR, from that mirror (docs/installer.md)
test-install image plan="distro/tests/install/erase.json":
    {{ install_test }} {{ quote(image) }} {{ quote(plan) }}

# Installs beside a fake Windows (ADR 0049): its disk made in the Arch container, then SherlockOS and Windows each started from GRUB (docs/installer.md)
test-install-beside image:
    distro/arch/container.sh distro/tests/install/windows-disk.sh
    export INSTALL_DISK=distro/tests/output/install-beside/windows.img INSTALL_OUTPUT=distro/tests/output/install-beside; {{ install_test }} {{ quote(image) }} distro/tests/install/beside.json

# Installs on a disk plugged as a real machine's (nvme, ahci, usb) with a graphics card (std, virtio), then boots it alone the same way (lot S-36, docs/installer.md)
test-install-hardware image bus vga="std":
    export INSTALL_BUS={{ quote(bus) }} INSTALL_VGA={{ quote(vga) }} INSTALL_OUTPUT=distro/tests/output/install-{{ bus }}-{{ vga }}; {{ install_test }} {{ quote(image) }}

# Sets Secure Boot up on the disk of an installed system in OVMF's Setup Mode, then starts it with Secure Boot on (ADR 0059, docs/secure-boot.md)
test-secure-boot disk="distro/output/disk/sherlockos.img":
    distro/builder/builder.sh run env BOOT_MEMORY="${BOOT_MEMORY:-2048}" BOOT_TIMEOUT="${BOOT_TIMEOUT:-300}" SECURE_BOOT_OUTPUT="${SECURE_BOOT_OUTPUT:-}" distro/tests/secure-boot.sh {{ quote(disk) }}

# Starts the disk test-install-encrypted left with Secure Boot and a TPM2: sealed, then opened without the password (ADR 0059, docs/secure-boot.md)
test-tpm disk="distro/tests/output/install-encrypted/disk.qcow2":
    distro/builder/builder.sh run env BOOT_MEMORY="${BOOT_MEMORY:-3072}" BOOT_TIMEOUT="${BOOT_TIMEOUT:-300}" TPM_OUTPUT="${TPM_OUTPUT:-}" distro/tests/tpm.sh {{ quote(disk) }} sherlock-bench

# Installs on an encrypted disk (ADR 0050), then types the passphrase the initramfs asks (docs/installer.md)
test-install-encrypted image:
    export INSTALL_PASSPHRASE=sherlock-bench INSTALL_OUTPUT=distro/tests/output/install-encrypted; {{ install_test }} {{ quote(image) }} distro/tests/install/encrypted.json

# The user's journey on the disk test-install made: logged in on the login screen with the keyboard, locked and unlocked, every application of the menu started (docs/user-journey.md)
test-journey disk="distro/tests/output/install/disk.qcow2":
    distro/builder/builder.sh run env BOOT_MEMORY="${BOOT_MEMORY:-3072}" BOOT_TIMEOUT="${BOOT_TIMEOUT:-1200}" distro/tests/journey.sh {{ quote(disk) }}

# Updates a system installed from the last preview (or from this key) to this run's repository with sherlockos-update, restarts it and compares it with a new installation (docs/updates.md)
test-upgrade image previous="":
    distro/arch/container.sh distro/tests/upgrade/prepare.sh {{ quote(previous) }}
    distro/builder/builder.sh run env BOOT_MEMORY="${BOOT_MEMORY:-3072}" BOOT_TIMEOUT="${BOOT_TIMEOUT:-300}" INSTALL_TIMEOUT="${INSTALL_TIMEOUT:-1800}" UPGRADE_TIMEOUT="${UPGRADE_TIMEOUT:-1800}" UPGRADE_OUTPUT="${UPGRADE_OUTPUT:-}" distro/tests/upgrade.sh {{ quote(image) }} distro/tests/output/upgrade/drive.img {{ quote(previous) }}

# Checks that the bench fails cleanly: initramfs without BOOT-OK, missing image
test-bench:
    {{ quote(just_executable()) }} witness silent
    distro/builder/builder.sh run distro/tests/test-bench.sh

# Builds our packages and the [sherlockos] pacman repository from the last commit, in the Arch container: distro/output/repo, unsigned (docs/packages.md)
packages:
    distro/arch/container.sh distro/packages/build.sh
    distro/arch/container.sh distro/packages/build-any.sh

# Replaces each package of distro/output/repo whose content is the one published now by the published package, its version and its signature; --dry-run only says which (docs/publishing.md)
reuse-packages *options:
    distro/arch/container.sh distro/packages/reuse.sh {{ options }}

# Signs distro/output/repo with the key given in PACMAN_SIGNING_KEY and PACMAN_SIGNING_KEY_ID (docs/packages.md)
sign-packages:
    distro/arch/container.sh --signing-key distro/packages/sign.sh

# Builds the install key with archiso from distro/output/repo (just packages first), in the privileged Arch container: distro/output/image (docs/image.md)
image:
    distro/arch/container.sh --privileged distro/image/build.sh

# Checks that pacman accepts distro/output/repo signed by the project's key, in the Arch container (docs/publishing.md)
test-signed-repo:
    distro/arch/container.sh distro/packages/tests/test-signed-repo.sh

# Tests the sherlockos-keyring recipe with a throwaway key, in the Arch container (docs/publishing.md)
test-keyring:
    distro/arch/container.sh distro/packages/tests/test-keyring.sh

# Tests the publication of the repository against a fake GitHub, in the Arch container (docs/publishing.md)
test-publish:
    distro/arch/container.sh distro/packages/tests/test-publish.sh

# Tests the reuse of the packages published unchanged, their signature and the check of a mixed release, in the Arch container (docs/publishing.md)
test-reuse:
    distro/arch/container.sh distro/packages/tests/test-reuse.sh

# Tests the recipe shared by the disk's build and the installer, on a root of files (docs/disk.md)
test-recipe:
    distro/disk/tests/test-recipe.sh

# Tests the tags of the version releases, then release.sh against a fake GitHub (docs/releases.md)
test-release:
    distro/packages/tests/test-release-tag.sh
    distro/packages/tests/test-release.sh

# Tests the automatic updates against a fake signed repository, in the Arch container (docs/updates.md)
test-update:
    distro/packages/sherlockos/boot/tests/test-grub-install.sh
    distro/packages/sherlockos/boot/tests/test-secure-boot.sh
    distro/packages/sherlockos/plymouth/tests/test-crypt-prompt.sh
    distro/packages/sherlockos/plymouth/tests/test-ask-password.sh
    distro/packages/sherlockos/plymouth/tests/test-backlight.sh
    distro/packages/sherlockos/boot-theme/tests/test-boot-theme.sh
    distro/packages/sherlockos/hardware/tests/test-hardware-packages.sh
    distro/packages/sherlockos/hardware/tests/test-hardware-offer.sh
    distro/packages/sherlockos/hardware/tests/test-hardware-report.sh
    distro/packages/sherlockos/hardware/tests/test-charge-limit.sh
    distro/packages/sherlockos/containers/tests/test-docker-group.sh
    distro/update/tests/test-pacnew.sh
    distro/arch/container.sh distro/update/tests/test-check.sh
    distro/arch/container.sh distro/update/tests/test-run.sh
    distro/arch/container.sh distro/update/tests/test-package.sh
    distro/arch/container.sh distro/packages/sherlockos/installer/tests/test-installer-update.sh
    distro/arch/container.sh distro/kernels/tests/test-versions.sh
    distro/update/tests/test-advance.sh
    distro/update/tests/test-check-migrations.sh
    distro/update/tests/test-migrate.sh
    distro/update/tests/test-migration-containers.sh
    distro/update/tests/test-migration-modules.sh
    distro/update/tests/test-modules.sh
    distro/update/tests/test-settings.sh
    distro/update/tests/test-migration-multilib.sh
    distro/update/tests/test-migration-multilib-database.sh
    distro/tests/upgrade/test-previous.sh

# Checks the scripts of the publication, of the updates and of the CI's machines with shellcheck (docs/publishing.md, docs/ci.md)
check-scripts:
    shellcheck -x .github/scripts/changes.sh .github/scripts/ci-host.sh
    shellcheck -x distro/packages/check-modules.sh distro/packages/check-published.sh distro/packages/publish.sh distro/packages/reuse.sh distro/packages/sign.sh distro/packages/release.sh distro/packages/build-any.sh distro/packages/tests/*.sh distro/packages/tests/fake-gh distro/packages/sherlockos-keyring/PKGBUILD distro/update/sherlockos-update distro/update/sherlockos-update-notify distro/update/sherlockos-update-settings distro/update/advance-arch-snapshot.sh distro/update/check-migrations.sh distro/update/tests/*.sh distro/packages/sherlockos-update/PKGBUILD distro/update/sherlockos-migrate distro/update/sherlockos-update-modules
    shellcheck -x distro/packages/sherlockos/boot/sherlockos-grub-install distro/packages/sherlockos/boot/tests/test-grub-install.sh
    shellcheck -x distro/packages/sherlockos/boot/sherlockos-secure-boot distro/packages/sherlockos/boot/sherlockos-secure-boot.post distro/packages/sherlockos/boot/tests/test-secure-boot.sh distro/tests/secure-boot.sh distro/tests/tpm.sh
    shellcheck -x distro/packages/sherlockos/plymouth/tests/test-crypt-prompt.sh distro/packages/sherlockos/plymouth/crypt-prompt.install
    shellcheck -s dash distro/packages/sherlockos/plymouth/crypt-prompt.hook
    shellcheck -x distro/packages/sherlockos/boot-theme/sherlockos-boot-theme distro/packages/sherlockos/boot-theme/render.sh distro/packages/sherlockos/boot-theme/tests/test-boot-theme.sh
    shellcheck -x distro/packages/sherlockos/plymouth/tests/test-ask-password.sh distro/packages/sherlockos/plymouth/ask-password.install
    shellcheck -s dash distro/packages/sherlockos/plymouth/ask-password distro/packages/sherlockos/plymouth/backlight
    shellcheck -x distro/packages/sherlockos/plymouth/tests/test-backlight.sh distro/packages/sherlockos/plymouth/backlight.install distro/packages/sherlockos/boot-theme/sherlockos-backlight-save
    shellcheck -s bash distro/packages/sherlockos/plymouth/zz-sherlockos-systemd.conf distro/packages/sherlockos/plymouth/zz-sherlockos-kms.conf
    shellcheck -x distro/kernels/build.sh distro/kernels/merge.sh distro/kernels/tests/test-versions.sh distro/packages/sherlockos/hardware/tests/*.sh distro/disk/drivers.sh
    shellcheck -s sh distro/packages/sherlockos/hardware/sherlockos-hardware-packages distro/packages/sherlockos/hardware/sherlockos-hardware-offer distro/packages/sherlockos/hardware/sherlockos-hardware-install distro/packages/sherlockos/hardware/sherlockos-hardware distro/packages/sherlockos/hardware/sherlockos-hardware-notify distro/packages/sherlockos/hardware/sherlockos-charge-limit
    shellcheck -x distro/packages/sherlockos/containers/sherlockos-docker-group distro/packages/sherlockos/containers/tests/test-docker-group.sh
    shellcheck -x distro/update/sherlockos-pacnew distro/update/tests/test-pacnew.sh
    shellcheck -s sh distro/packages/sherlockos-keyring/sherlockos-keyring.install distro/packages/sherlockos/sherlockos-plymouth.install
    shellcheck distro/update/migrations/[0-9]*
    shellcheck -x distro/tests/upgrade.sh distro/tests/upgrade/*.sh
    shellcheck -x distro/tests/journey.sh distro/tests/journey/*.sh
    shellcheck -x distro/disk/build.sh distro/disk/sherlockos-install-recipe distro/disk/recipe-files.sh distro/disk/tests/*.sh
    shellcheck -x distro/packages/sherlockos/installer/sherlockos-installer-update distro/packages/sherlockos/installer/tests/*.sh
    shellcheck -s sh distro/packages/sherlockos/installer/sherlockos-install-auto
    shellcheck -s sh distro/tests/laptop/guest-sleep.sh

# Builds the disk image of an installed system (GRUB, btrfs, snapper) from distro/output/repo, in the privileged Arch container: distro/output/disk (docs/disk.md)
disk:
    distro/arch/container.sh --privileged distro/disk/build.sh

# Builds the kernel set (Arch's kernels and NVIDIA libraries at the versions of distro/kernels/set, our NVIDIA modules for both kernels) in the Arch container: distro/output/kernels (docs/kernels.md)
kernels:
    distro/arch/container.sh distro/kernels/build.sh

# The translations' keys missing in each language, and those no code names (ADR 0047).
i18n-missing:
    cargo test -q -p sherlock-ui --test i18n -- --ignored --nocapture missing_keys
