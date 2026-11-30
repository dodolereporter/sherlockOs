# ADR 0045: The [sherlockos] repository on GitHub Releases, behind a signed index

- Status: accepted (2026-11-28)
- Date: 2026-11-28
- Lot: S-12b (decision of the author, 2026-11-28: GitHub Releases)

## Context

ADR 0040 left open where the `[sherlockos]` pacman repository is published, hence the `Server`
line of an installed system. On 28 November 2026 the author chose the releases of the GitHub
repository: no server to keep, and the CI's own `GITHUB_TOKEN` publishes, without an SSH secret.

pacman reads a repository at one address: `sherlockos.db` (and its `.sig`), then the packages
the database names. A release's assets cannot be replaced together: each one is deleted, then
uploaded again. A single "current" release whose assets were replaced would, for a few seconds
or for good if the run stops, serve a new database naming packages not there yet, or an old
database beside new packages: a client updating in between would fail, or worse, install a mix.

## Decision

**One release per build, never changed.** The CI publishes each signed repository of `main` as
a release of its own, tagged `repo-<YYYY.MM.DD>-<n>` (the n-th of the day), marked as a
prerelease so that it never becomes the project's "latest" release. It is created as a draft,
its assets are uploaded, then it is published: nobody sees a half-uploaded release. The CI does
it only once the install key built from that repository has booted in the QEMU bench, and only
for a repository signed by the project's key.

**A signed index names the release in use.** The release `repo-current` holds one asset,
`sherlockos-index.asc`: a few lines (`format`, `serial`, `tag`, `commit`), clear-signed by the
same key as the packages. The `serial` grows with every index, so a client refuses an older
index replayed to it.

**The client moves itself from one release to the next.** In an installed system, the
`[sherlockos]` section of `pacman.conf` includes `/etc/pacman.d/sherlockos-mirrorlist`, whose one
`Server` line names a dated release:
`https://github.com/sherlock-kernel/SherlockOS/releases/download/repo-2026.11.28-1`. The update
service (S-19) downloads the index, checks its signature with the key of `sherlockos-keyring`
and its serial, then rewrites the mirrorlist (a new file renamed over the old one) before
`pacman -Syu`. Between two moves, everything pacman reads comes from one release that never
changes. An index missing or badly signed changes nothing: the machine stays on its release.

**Old releases are kept to go back.** The 5 last dated releases stay (`REPO_KEEP_RELEASES`, a
variable of the repository), never the one the index names. Going back is a new index that names
an older release, signed in the CI by the workflow `Repository index`, run by hand.

**The key reaches machines in `sherlockos-keyring`**, as `archlinux-keyring` does: the public
key, its primary keys trusted, populated by `pacman-key` when the package is installed.

## Amendment of 2026-11-28: Arch's packages at the date the CI tested

The author decided that an installed system takes Arch's packages at the date of the Arch Linux
Archive the CI built and booted the release with, not from Arch's live mirrors:

- the index carries that date, `arch_snapshot=YYYY/MM/DD`, read from `distro/arch/snapshot` of
  the commit published;
- the update service writes two mirrorlists from one index: `sherlockos` (the dated release) and
  `arch` (`https://archive.archlinux.org/repos/<date>/$repo/os/$arch`, for `[core]`, `[extra]`
  and `[multilib]`), in a folder named by the index's serial, then switches the link
  `/etc/pacman.d/sherlockos-mirrors` to it in one rename: pacman never reads a release of ours
  with Arch's packages of another date. `pacman.conf` includes
  `/etc/pacman.d/sherlockos-mirrors/sherlockos` and `/etc/pacman.d/sherlockos-mirrors/arch`;
- every week, and by hand, the workflow `Arch snapshot` opens a pull request that moves
  `distro/arch/snapshot` to yesterday; it is merged only when the CI (packages, image, boot) is
  green, and machines follow with the next release.

So the `/etc/pacman.d/sherlockos-mirrorlist` of the decision above becomes
`/etc/pacman.d/sherlockos-mirrors/sherlockos`. Arch's security updates reach machines once a
week at most, after our CI: the cost of updates that were all tested together.

## Amendment of 2026-11-30: moved to sherlock-kernel/packages

The repository moved to the organisation `sherlock-kernel` (`sherlock-kernel/SherlockOS`; the old
address redirects). On 30 November 2026 the author decided that its releases are its versions
alone (ADR 0046), and that the `[sherlockos]` repository goes to a repository of its own,
`sherlock-kernel/packages`, public and holding nothing else (lot Q-99):

- the dated releases and `repo-current` are made there, with the same rules (draft first, signed
  index, the 5 last kept); the address of a release becomes
  `https://github.com/sherlock-kernel/packages/releases/download/repo-<YYYY.MM.DD>-<n>`, and
  `sherlockos-update`'s defaults `index_url` and `releases_url` point there;
- the CI's `GITHUB_TOKEN` cannot write another repository: the job `publish` and the workflow
  `Repository index` use the secret `PACKAGES_TOKEN`, a fine-grained token that may write the
  contents of `sherlock-kernel/packages` alone. Without it they fail, and publish nowhere else;
  `publish.sh` refuses the OS's repository;
- the tags of `sherlock-kernel/packages` are made on its own branch, which does not hold the
  OS's commits: the index and the notes name the commit of SherlockOS;
- no migration: the addresses are defaults of the package, and the mirrorlist is written again
  from the first index read at the new address (`docs/publishing.md`, `docs/updates.md`).

So the first consequence below becomes: the job that publishes is the only one given a token that
may write, and a token of the author's to keep current.

## Consequences

- No server, no SSH secret: the job that publishes is the only one whose token may write.
- Every commit of `main` that changes the repository becomes a release: the releases page fills
  with prereleases; the 5 kept and `repo-current` are what stays.
- GitHub's limits apply: an asset under 2 GiB, 1000 assets per release, asset names of letters,
  digits, `.`, `_` and `-` only (pacman's versions with an epoch, `1:2.0`, cannot be published as
  they are). No limit on a release's total size or on downloads is written, under GitHub's
  acceptable use. The sets of kernels of ADR 0042 (about 250 MB) are copied into each release.
- A machine depends on github.com to update. A mirror would be another `Server` line in the
  mirrorlist written by the service.
- Going back on the repository does not downgrade a machine that already updated (pacman never
  downgrades on `-Syu`): it stops the spread. The machine itself goes back with its snapshot
  (S-19, ADR 0042).
- The image (S-15) must write the first mirrorlist, naming the release it was built from, and
  ship `sherlockos-keyring`.

## What would make us reconsider

- GitHub limits the downloads of release assets, or refuses this use of releases.
- The repository grows past what a release can hold (1000 assets, 2 GiB per asset).
- The author gets a server: the same layout (dated folders, a signed index) moves there.
