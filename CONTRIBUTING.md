# Contributing to SherlockOS

Thanks for your interest. SherlockOS is a passion project with a high bar for finish: a small,
well-tested change is worth more than a large one. This page holds the rules of the repository;
`docs/identity.md` gives the visual identity and the mascot, and `docs/plan.md` the plan (in
French).

By taking part, you agree to follow the [code of conduct](CODE_OF_CONDUCT.md).

## Before you start

- **Look at the [roadmap](ROADMAP.md).** Work is cut into lots with an ID (`D-21`, `E-03`,
  `Q-30`…). Pick a planned lot, or open an issue to propose one, and say you are on it so that
  two people do not do the same thing.
- **Architecture decisions go through an ADR.** Copy `docs/adr/0000-modele.md` under the next
  number, in English, and open it as its own pull request. A decision applies only once the
  author has approved it. The frozen decisions (ADRs 0001 to 0013) are not discussed inside a
  lot.
- **Bugs and ideas**: use the issue templates. **Vulnerabilities**: never in an issue, see
  [SECURITY.md](SECURITY.md).

## Build

Prerequisites (Debian or Ubuntu names):

```sh
sudo apt install gcc libc6-dev python3 \
  libxkbcommon-dev libwayland-dev libudev-dev libinput-dev libseat-dev libgbm-dev libdrm-dev \
  xwayland libegl1 libegl-mesa0 dbus-daemon mesa-vulkan-drivers bubblewrap
```

Then `rustup` and [`just`](https://github.com/casey/just). The Rust version comes from
`rust-toolchain.toml` and installs itself; do not change it (it is copied into `rust-version` of
the root `Cargo.toml`, both change together). `just mascot` fetches Sherlock's 3D model, which
the mascot's tests need.

| Command | What it does |
| --- | --- |
| `just verify` | Everything the CI checks: `fmt-check`, `check-language`, `lint`, `test` |
| `just fmt` | Applies the format |
| `just check-language` | Reports French left in development text |
| `just lint` | Clippy on the whole workspace, warnings refused |
| `cargo test -p <crate> <filter>` | The tests of your crate, faster than the whole suite |

`just verify` must pass before you open a pull request; the CI runs the same command (see
`docs/ci.md`). Build container: `just builder`, `just in-builder <command>`, `just test-builder`,
`just test-builder-repro` (see `docs/build.md`). Boot bench: `just test-boot [image]`,
`just witness`, `just test-bench` (see `docs/boot-tests.md`). `docs/ci.md` says what each
prerequisite is for.

See the [README](README.md#try-it-in-a-window) to run the desktop nested in a window.

## Layout

| Folder | Content |
| --- | --- |
| `distro/` | Build container, package recipes, image factory, boot tests |
| `desktop/compositor/` | Wayland compositor, on Smithay (binary) |
| `desktop/sherlock-ui/` | Colors, radii, typography, components (library) |
| `desktop/<program>/` | One crate per shell program and per application |
| `sherlock/sherlockd/` | Daemon of the Sherlock agent (binary) |
| `sherlock/<server>/` | Consent broker and one crate per MCP server |
| `docs/plan.md` | Plan, milestones, lots |
| `docs/identity.md` | Visual identity, design boards, the mascot |
| `docs/adr/` | Decision records, starting from `docs/adr/0000-modele.md` |
| `docs/design/` | Boards and pictures of Sherlock. Visual reference, do not modify it |
| `prototypes/` | Throwaway prototypes, outside the main workspace |
| `third_party/` | Patched copies of published crates, each with its `SHERLOCKOS.md` |
| `assets/` | Data shipped with the desktop: wallpapers, icons, cursors |

At the root: the workspace `Cargo.toml`, `rust-toolchain.toml`, `rustfmt.toml`, `clippy.toml`,
`.editorconfig`, `justfile`.

## Language

All development is in English (ADR 0017): identifiers, names of folders, crates, binaries, files
and recipes, command-line options, environment variables, code comments, technical documentation,
commit messages and pull requests.

The user interface stays in French, addressing the user as "tu": never translate interface text
(the strings of `sherlock_ui`, messages shown to the user, what Sherlock says, `.desktop` files).

ADRs 0000 to 0016 stay in French for the record, and so do `docs/design/` and `docs/plan.md`
(which may cite old names: the current ones are those of the code). `just check-language`
reports French left in comments, file names and identifiers; it ignores string literals and
French quotes « … » in docs.

## Stability rules

1. The main branch is always green. Nobody pushes to it directly.
2. One lot, one branch, one pull request. About 600 changed lines at most, generated and
   vendored code excluded.
3. The CI is mandatory: format, clippy without warnings, tests, image build, boot in QEMU.
4. Every lot ships its tests and its doc page.
5. No `unsafe` without a comment that justifies it. No `unwrap` outside tests.
6. Every new dependency is justified in the pull request, with a pinned version.
7. Every architecture decision goes through an ADR in `docs/adr/`.
8. In doubt, stop and ask your question in the pull request rather than guessing.
9. Nothing that touches the kernel, the driver, the lock, the login or Sherlock's consents is
   merged without a test on real hardware.

## Rules of the code
- **Lints** are defined once in `[workspace.lints]` of the root `Cargo.toml`, and every crate
  takes them with `[lints] workspace = true`. Never disable one to get the CI to pass.
- **No `unwrap`, `expect`, `println!`, `eprintln!` or `dbg!` outside tests.** Every `unsafe`
  block has a `// SAFETY:` comment, every public `unsafe` function a `# Safety` section.
- Typed errors in libraries, errors with context in binaries, logs with `tracing`.
- **No color, size or interface text hard-coded outside `desktop/sherlock-ui`.**
- **Every external input is bounded and validated**: files, D-Bus, Wayland requests, network.
  Nothing blocking on the interface thread.
- **Every new dependency is justified in the pull request**, with a pinned version and its
  license (it must be compatible with GPL-3.0-or-later; see [THIRD_PARTY.md](THIRD_PARTY.md)).
- **Every lot ships its tests and its doc page** in `docs/`.
- **Nothing made up**: no number, measure or compatibility that was not tested. Say what was not
  tried for real.
- **No test and no lint rule disabled** to get the CI to pass, and no frozen decision or
  architecture changed without an approved ADR.
- **No secret in the repository**, and Sherlock never acts without going through the consent
  broker.
- **Never change the files of Sherlock's 3D model**: they are produced in their own repository
  (`docs/identity.md`). Never copy the design, logo or icons of another brand.
- A lot is done once each of its acceptance criteria was run, not before.
- No accents in file and folder names. The OS is called SherlockOS; how to write it in a shown
  text, a path, a variable or a D-Bus name: ADR 0022.
- No personal data in code, fixtures or screenshots: no real names, user names, network names,
  serial numbers or e-mail addresses. Use made-up ones.

### The finish of a Mac

Any change to the interface is judged on how it feels, after macOS and iOS:

- animations on the way in **and** on the way out, with the durations of `sherlock_ui::motion`;
- hover, pressed and disabled states;
- rubber-band at the limits;
- "…" rather than clipped text;
- the right cursor;
- a layout that adapts to every screen size and scale: small laptop, 1920 × 1080, 4K, scales
  1.25, 1.5 and 2. Nothing computed for a single screen.

**Screenshots at two sizes at least, one of them 1920 × 1080**, light and dark themes when
both apply, are part of the pull request. Take them from your own windows only.

## Pull requests

- **One lot, one branch, one pull request.** Branch `lot/<ID>` from an up-to-date `main`.
- **About 600 changed lines at most**, generated code excluded. Split a larger lot into stacked
  pull requests (`D-21c1`, `D-21c2`…).
- **Commits**: `<ID>: <what changes>`, in English, in the present tense. Example:
  `D-10: add window moving`.
- **The CI must be green**: both `verify` (CI Rust) and `test-boot` (CI boot). There is no
  branch protection: a pull request is never merged with a red CI.
- Fill in the template: the lot, what changes, the tests, the screenshots, and what was **not**
  tried for real (on hardware, in a real session).
- Changes that touch the kernel, the driver, the lock, the login or Sherlock's consents are
  merged only after a test on real hardware (rule 9).

## License of contributions

There is no contributor license agreement and no sign-off required. **By opening a pull
request, you agree that your contribution is published under the GNU General Public License,
version 3 or later**, like the rest of the code, and that you have the right to submit it. A
`Signed-off-by` line (`git commit -s`) is welcome but not needed.

Contributions to the reserved identity (name, logo, mascot, wallpapers): see
[TRADEMARKS.md](TRADEMARKS.md).
