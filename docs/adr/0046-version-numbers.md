# ADR 0046: Version numbers YEAR.MAJOR.MINOR

- Status: accepted (2026-11-28)
- Date: 2026-11-28
- Lot: S-25 (decision of the author)

## Context

SherlockOS had no version: the workspace said `0.0.0`, the packages of the CI
`0.0.0.r<commits>.g<commit>` (ADR 0040), and the plan spoke of a "0.1" (milestone J10). A version
is now needed for the install key, `/etc/os-release`, the release notes and the updates. It
must say how recent a release is, order correctly for pacman, and leave room for betas.

## Decision

**YEAR.MAJOR.MINOR.**

- **The year is the one in which the major series becomes stable.** The betas before it carry
  the same year, even when they come out the year before. A fix of a series keeps the year of
  its series.
- **Now:** the betas are `2027.0.x`, from today. Then `2027.1.0` is the first stable release,
  `2027.1.1`, `2027.1.2`… its fixes, even when they come out in 2028.
- **Betas of the following majors** carry a suffix: `2027.2.0-beta.1`, `2027.2.0-beta.2`…,
  written `2027.2.0beta1` for pacman, which orders it before `2027.2.0` and after every
  `2027.1.x` (checked with `vercmp` by a test).
- **Development builds** (the packages of the CI): `<version>.r<commits>.g<commit>`, for instance
  `2027.0.1.r1234.g0123abc`, always growing. `<version>` is the last release: a build made after
  `2027.0.1` is newer than it, and older than `2027.0.2`.
- **One file holds the version**: `VERSION` at the root of the repository. The workspace's
  `Cargo.toml`, the recipes and `os-release` read it, or are checked against it. A release is a
  commit that changes `VERSION`, tagged `v<version>`; the CI builds its packages without the
  `.r…` suffix.
- **One codename per major**, in this order: « Lisbon » (`lisbon`) for 2027, its betas `2027.0.x`
  and its stable `2027.1`; then « Cho » (`cho`), « Rigsby » (`rigsby`), « Van Pelt » (`vanpelt`),
  « Minelli » (`minelli`), « Hightower » (`hightower`), « LaRoche » (`laroche`), « Bertram »
  (`bertram`), « Abbott » (`abbott`), « Wylie » (`wylie`), « Fischer » (`fischer`).
- **`/etc/os-release`**: `VERSION="2027.0.1 (Lisbon)"`, `VERSION_ID=2027.0` (year and major),
  `VERSION_CODENAME=lisbon`.
- **The repository's releases stay apart.** The releases `repo-YYYY.MM.DD-n` of the pacman
  repository (lot of the updates, ADR 0045 proposed) are not versions of the OS; the signed index
  of the repository may carry the version of the OS it holds.

## Consequences

- Milestone J10, the "0.1", becomes the first public beta, `2027.0.x`.
- `VERSION` starts at `2027.0.0`: no release yet, the development builds are `2027.0.0.r…`.
- The crates of the workspace take the version of `VERSION` (SemVer accepts `2027.0.0` and
  `2027.2.0-beta.1`): `Cargo.lock` changes with each release.
- Every place that shows the version reads it from `/etc/os-release` (Control Room's "About",
  Sherlock), never from a constant of its own.

## What would make us reconsider

- A major series becomes stable in a year other than the one announced by its betas: its betas
  keep their year, and the stable release takes it too, as this ADR says; only if that confuses
  users would the rule change.
