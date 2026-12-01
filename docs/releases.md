# Releases of SherlockOS

A version of SherlockOS (`VERSION`, ADR 0046) reaches people through releases of the GitHub
repository `sherlock-kernel/SherlockOS`: betas, then release candidates, then the version itself, each with the ISO of the
install key. Every one is kept. The workflow **Release** cuts them, by hand, from `main` (lot
S-24, amendment of 2026-11-29 to ADR 0046, proposed).

## Two kinds of releases, in two repositories

| Tag | Repository | What it is | Made by | Kept |
| --- | --- | --- | --- | --- |
| `v2027.0.0-beta.1`, `v2027.0.0-rc.1`, `v2027.0.0` | `sherlock-kernel/SherlockOS` | A version: the ISO, `SHA256SUMS`, its signature, the notes | The workflow Release, by hand | All, forever |
| `repo-<YYYY.MM.DD>-<n>`, `repo-current` | `sherlock-kernel/packages` | The `[sherlockos]` pacman repository and its index (`docs/publishing.md`) | The job `publish` of CI distro, at each change of `main` | The 5 last, and the one the index names |

Since lot Q-99 (30 November 2026) the page Releases of SherlockOS shows its versions alone: the
technical releases of the repository are published in `sherlock-kernel/packages`. `publish.sh`
refuses to publish to the OS's repository, and only ever removes `repo-*` releases (and only their
drafts): a test of `just test-publish` checks that releases of versions, drafts included, stay.
The workflow Release reads nothing of `sherlock-kernel/packages`: the ISO it publishes holds the
packages it was built with, and it only checks that the job `publish` of that run passed.

## The cycle

`VERSION` holds the version being prepared, `2027.0.0`, without a suffix; it does not change
for a prerelease.

1. **Betas**: `v2027.0.0-beta.1`, `-beta.2`… as often as needed.
2. **Release candidates**: `v2027.0.0-rc.1`, `-rc.2`…; once one is out, no more betas.
3. **The version**: `v2027.0.0`, GitHub's latest release.
4. A pull request then moves `VERSION` to the next version (`2027.0.1`); no release of
   `2027.0.0` can be cut any more.

| Kind | Tag | Title | On GitHub |
| --- | --- | --- | --- |
| `beta` | `v<VERSION>-beta.<n>`, `n` one more than the greatest | « SherlockOS 2027.0.0 Lisbon — beta 1 » | Prerelease |
| `rc` | `v<VERSION>-rc.<n>` | « SherlockOS 2027.0.0 Lisbon — RC 1 » | Prerelease |
| `final` | `v<VERSION>` | « SherlockOS 2027.0.0 Lisbon » | Latest release |

The codename comes from `distro/packages/sherlockos/release/codenames`, the file `os-release` is
made from.

## The notes

The notes are in English, then in French (decision of the author, 1 December 2026), as SherlockOS
is in English by default. A release starts with its presentation, when the commit has one:
`docs/releases/<version>.md`, named after the tag without its `v` (`2027.0.0-beta.2.md`), in
English: what is new, how to install and what is known not to work. Then come how to check the
ISO, then the same presentation in French, `docs/releases/<version>.fr.md`, and how to check the
ISO in French, folded under « Français », then the pull requests merged since the version before,
folded too. In both files, `@TAG@` and `@REPO@` become the tag and the repository, for links and
pictures at this release. Beta 1 was published with its French presentation alone (its title says
« bêta 1 »); both files are kept for it.

## Cutting a release

1. Check that **CI distro** passed on the head of `main` with every job green, the job `publish`
   included: Actions, CI distro, the last run of `main`. If the head of `main` is a commit CI
   distro did not build (a change of the docs only), or its run is more than 3 days old (the ISO
   is kept 3 days), run CI distro by hand on `main` (`Run workflow`) and wait for it.
2. Actions, **Release**, `Run workflow`, on `main`, with the kind (`beta`, `rc` or `final`) and
   `dry_run` ticked: the run checks everything and signs, then shows the tag and the files in its
   log and the notes in its summary, without publishing.
3. The same again, `dry_run` unticked.

`distro/packages/release.sh` refuses, and nothing is published, when:

- the commit is not on `main`, or `VERSION` has a suffix;
- the tag would be `v<VERSION>` and it exists (the version is out: `VERSION` moves first), or a
  beta comes after a release candidate;
- a draft of the same tag was left by a stopped run: remove it on the releases page, then run
  again (the script never removes a release);
- the last run of CI distro for the commit on `main` (a push or by hand) did not finish, or one
  of its jobs is not green (`changes`, `scripts`, `packages`, `image`, `install`, `publish`);
- that run's artifact `sherlockos-image` has expired;
- `SHA256SUMS.sig` is not a good signature of the project's public key;
- the notes speak of how the code is written (`release_unlisted`).

The release is created as a draft, its files are uploaded, then it is published, which makes the
tag on the commit.

## What a release holds

| File | Content |
| --- | --- |
| `sherlockos-2027.0.0-beta.2-x86_64-net.iso` | The install key CI distro built from the commit, booted in QEMU, and installed from, one file (ADR 0055) |
| `SHA256SUMS` | The SHA-256 of the ISO |
| `SHA256SUMS.sig` | Its detached signature by the subkey that signs the repository (`docs/publishing.md`) |

GitHub refuses a file of 2 GiB or more: `release.sh` refuses an ISO that large
(`RELEASE_ASSET_LIMIT`), and never compresses nor cuts it. Since ADR 0055 the key is about 1 GiB:
it holds the installer alone, and downloads the system from the repository. Beta 1's key, which
carried it, was published in three parts (`….iso.part01` to `.part03`, put back together by
`cat`).

**The packages the key installs.** The job `publish` of the same run says which release of
`sherlock-kernel/packages` it published, and the date of Arch's archive (the artifact
`sherlockos-published`, kept 3 days as the ISO); `release.sh` refuses a run without it and writes
both in the notes, as a comment of one line:
`<!-- sherlockos-packages: tag=repo-YYYY.MM.DD-N arch_snapshot=YYYY/MM/DD -->`. That is the
system tested with the key: `publish.sh` keeps that release for ever (`docs/publishing.md`), and
`previous.sh` reads it for the upgrade test.

The notes start with how to check the ISO, say that the installation needs a network (wired or
Wi-Fi), then list the pull requests merged since the release
before (`git describe --tags --match 'v20*'`), or since the start for the first one: the title of
each, without its lot, under a heading given by the lot's prefix.

| Prefix | Heading |
| --- | --- |
| `D`, `C`, `P`, `UI`, `CR` | « Desktop » |
| `E` | « Evidence » |
| `A`, `M` | « Sherlock » |
| `S`, except `S-21` | « Distribution » |
| `S-21` | « Installer » |
| `J`, `L`, `I` | « Gaming », « Lab », « Languages » |
| `Q` | « CI and quality » |
| Anything else | « Other » |

A subject about how the code is written (co-authors, generated text and the like:
`release_unlisted` in `release.sh`) is left out of the notes, and the notes are checked again
before publishing. What Sherlock does stays, Claude Code and its agent included.

## Checking an ISO

In the folder of the downloaded files:

```sh
curl -fsSLO https://raw.githubusercontent.com/sherlock-kernel/SherlockOS/v2027.0.0-beta.1/distro/packages/sherlockos-keyring/sherlockos.key
gpg --show-keys sherlockos.key    # B613F8D08D736C7439BB44E13376EEDF02A88EAA
gpg --import sherlockos.key
gpg --verify SHA256SUMS.sig SHA256SUMS
cat sherlockos-2027.0.0-beta.1-x86_64.iso.part* >sherlockos-2027.0.0-beta.1-x86_64.iso   # beta 1 only, in parts
sha256sum -c --ignore-missing SHA256SUMS
```

`gpg` must say "Good signature"; `sha256sum` must say `OK` for every file.

## Not done yet: the system knowing its prerelease

An image of a prerelease still says `2027.0.0 (Lisbon)` in `/etc/os-release` and in
`sherlockos-update`, not « 2027.0.0 beta 1 (Lisbon) »; `BUILD_ID` (the version of its packages,
`2027.0.0.r<commits>.g<commit>`) tells two builds apart. The release reuses the ISO CI distro built
before anyone chose to make it a beta: putting « beta 1 » in it means building it for the beta,
which this lot does not do. A later lot could give CI distro's `workflow_dispatch` a `prerelease`
input, passed to the recipe of `sherlockos-release` as a variable, with the job `publish` skipped
for such a run (its packages would otherwise tell every installed machine it is a beta), and have
Release take the ISO of that run and check its `os-release`.

For the same reason, the packages of a release's ISO carry the development version, built before
the tag existed. A run of CI distro on the commit of a `final` tag would name them `2027.0.0`,
older for pacman than the `2027.0.0.r…` builds before it: CI distro is not run by hand on that
commit.

## Tests

- `distro/packages/tests/test-release-tag.sh`: the tags (first beta, the next, a release
  candidate after betas, the version, a tag that exists, a beta after a release candidate), the
  titles and the headings. Bash only.
- `distro/packages/tests/test-release.sh`: `release.sh` against `fake-gh`, a throwaway key and a
  small history: a dry run publishes nothing; the files, `SHA256SUMS` checked with `gpgv` and
  `sha256sum`, the prerelease and latest flags, the notes and the release of the packages they
  name; an ISO over the limit refused, never cut; each refusal; no release removed. Needs git,
  gpg and jq.

`just test-release` runs both, as the job `scripts` of CI distro. Not tried: a real release on
GitHub, which needs the key and a green run of CI distro on `main`.
