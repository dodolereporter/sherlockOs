# Publishing the [sherlockos] repository

The signed `[sherlockos]` pacman repository (`docs/packages.md`) is published as the assets of
GitHub releases, behind a signed index that installed systems follow (ADR 0045). Lot S-12b brings
the key to installed systems, in the `sherlockos-keyring` package; lot S-12c publishes. Since lot
Q-99 (30 November 2026, amendment to ADR 0045) these releases are those of a repository of their
own, `sherlock-kernel/packages`, so that the releases of `sherlock-kernel/SherlockOS` are its
versions alone (`docs/releases.md`).

## Layout

| Path | Content |
| --- | --- |
| `distro/packages/sherlockos-keyring/` | The recipe of `sherlockos-keyring`; the public key goes in `sherlockos.key` |
| `distro/packages/build-any.sh` | Builds `sherlockos-keyring` (and `sherlockos-update`, `docs/updates.md`) into `distro/output/repo`, after `build.sh` (`just packages`) |
| `distro/packages/reuse.sh` | Takes each package published unchanged from the release published, with its version and signature (lot S-37, below) |
| `distro/packages/publish.sh` | Publishes `distro/output/repo` as a release of `PACKAGES_REPOSITORY`, points the index at it, removes old releases |
| `distro/packages/tests/` | `test-keyring.sh`, `test-publish.sh` with a fake `gh`, `test-reuse.sh`, and `fake-repo.sh`: a throwaway key, small packages, a signed repository |
| `.github/workflows/repo-point.yml` | Points the index at an older release, by hand |

Without `sherlockos.key`, `build-any.sh` builds no keyring and says so; a repository without
`sherlockos-keyring` is never published.

On `main`, once `sign.sh` has signed, `test-signed-repo.sh` (`just test-signed-repo`) trusts the
key as a new machine does, then checks that pacman accepts the database, installs
`sherlockos-keyring` from it, and that every package is signed by the project's key: the CI
stops there otherwise.

## On GitHub

The releases are those of `sherlock-kernel/packages`, a public repository that holds nothing else
(a README, its first commit, made by `publish.sh` when it found the repository empty). The releases
of versions (`v2027.0.0-beta.1`…, with the ISO) are another kind, in `sherlock-kernel/SherlockOS`,
never removed: `docs/releases.md`. `publish.sh` refuses the OS's repository as
`PACKAGES_REPOSITORY`, and only removes `repo-*` releases.

| Release of `sherlock-kernel/packages` | Content | Changes |
| --- | --- | --- |
| `repo-2026.11.28-1`, `-2`… | `sherlockos.db`, `sherlockos.files`, every package, each with its `.sig` | Never, once published |
| `repo-current` | `sherlockos-index.asc` | Its one asset, at each publication |

The index, clear-signed by the project's key:

```text
format=1
serial=20261128153000
tag=repo-2026.11.28-1
commit=<the commit of SherlockOS the repository was built from>
arch_snapshot=2026/11/27
```

An installed system writes the release of the index, and Arch's archive at `arch_snapshot`,
into two mirrorlists behind one link, `/etc/pacman.d/sherlockos-mirrors` (`docs/updates.md`),
included by `pacman.conf`:

```ini
[sherlockos]
SigLevel = Required DatabaseRequired
Include = /etc/pacman.d/sherlockos-mirrors/sherlockos

[core]
Include = /etc/pacman.d/sherlockos-mirrors/arch
# the same for [extra] and [multilib]
```

```ini
# sherlockos-mirrors/sherlockos
Server = https://github.com/sherlock-kernel/packages/releases/download/repo-2026.11.28-1
# sherlockos-mirrors/arch
Server = https://archive.archlinux.org/repos/2026/11/27/$repo/os/$arch
```

The update service (S-19) checks the index's signature and that its `serial` is greater than the
last one it took, then replaces the mirrorlist; pacman then reads one release from start to end.

## In the CI

Job `publish` of `.github/workflows/ci-distro.yml`, after `scripts`, `repository` (our packages
and the kernel set, `docs/kernels.md`), `image` (which also builds and boots the disk), `install`
and `upgrade`:

- only on `main`, on a push or by hand (not the Monday rebuild, which would publish the same
  versions again);
- only when `repository` signed the repository (the `sherlockos-repo` artifact, never
  `sherlockos-repo-development`), and the install key (with each kernel and its NVIDIA module),
  the installation and the disk of an installed system built from it booted to `BOOT-OK`;
- with the secret `PACKAGES_TOKEN` for this job alone (below); the CI's own `GITHUB_TOKEN` only
  reads, and the signing subkey is given to the step that signs. Without `PACKAGES_TOKEN` the job
  fails at its first step, `::error::PACKAGES_TOKEN missing: …`, and publishes nothing, anywhere.

`publish.sh release`:

1. refuses a development build, a repository without `sherlockos-keyring`, an unsigned package,
   a signature that is not the project's key, an asset name GitHub would change, an asset of
   2 GiB or more, more than 1000 assets;
2. removes a draft left by a stopped run;
3. gives `sherlock-kernel/packages` its first commit if it has none (GitHub makes a release on a
   commit), creates `repo-<date>-<n>` as a draft on its branch, uploads the assets, publishes it,
   and downloads `sherlockos.db` back from the public address to compare it;
4. signs a new index and replaces it in `repo-current` (created the first time);
5. removes the dated releases beyond the `REPO_KEEP_RELEASES` last ones (5 by default, a variable
   of the repository), never the one the index names, nor one a version of SherlockOS names in its
   notes (`<!-- sherlockos-packages: tag=… -->`, written by `release.sh`): the system that
   version's install key was tested with, kept for ever (ADR 0055). When the versions of
   `sherlock-kernel/SherlockOS` cannot be read, nothing is removed.

Then `check-published.sh` reads the publication back as an installed system does, over the
network: the index at the default `index_url` of `sherlockos-update` (read from the script itself),
over https with GitHub's redirections, signed by the project's key, naming the release just made;
then that release's `sherlockos.db` and its signature, and, since lot S-37, every package the
database names: served at its size, with a `.sig` (the one in the database, when it holds one),
which is checked against the package for those under 16 MiB. A publication an installed system
could not follow turns `main` red. Before lot Q-100 nothing checked this path: the tests read their index by
`file://`, and `sherlockos-update` did not follow GitHub's redirections (fixed in lot Q-99).

A run stopped at any point leaves the clients on a complete release: before step 4 the index
still names the previous one; during it, the index is missing for a moment and clients keep their
release.

## Only what changed (lot S-37)

Each commit gives our packages a new version (`2027.0.0.r<commits>.g<commit>`, ADR 0046), so
before lot S-37 an installed system downloaded every one of them at each update, about 375 MB,
wallpapers included, although most had not changed. Since then the job `repository` runs
`distro/packages/reuse.sh` after adding the kernel set and before signing, on pull requests too
(their image, installation and upgrade test what `main` would publish):

1. it reads the index of `repo-current` and the database of the release it names, both checked
   against the project's key (`sherlockos-keyring/sherlockos.key`);
2. for each package built whose name is in that release:
   - the same file (its SHA-256 is the database's, as Arch's kernels): kept, with the published
     signature;
   - otherwise the published file is downloaded, checked to be the file of the signed database
     with a signature of the project's key, and the two are compared on what they install: each
     file's type, mode, owner, link and SHA-256, and `.PKGINFO` without `pkgver`, `builddate`,
     `packager`, `size`, `makedepend` and `checkdepend` (dependencies, conflicts, backups and
     `.INSTALL` count); `.BUILDINFO` and `.MTREE` describe the build and are left out. The same:
     the published package replaces the one built, **with its version and its signature**.
     Different: the one built is kept; a package that changed without a new version gets a
     warning, since installed systems will not take it (`broadcom-wl` and `broadcom-wl-lts` got
     it at each build of the kernel set until lot S-39: `docs/kernels.md`, « Reproducible
     modules »);
   - a package with extended attributes (file capabilities, which the comparison does not read)
     is never reused; none of ours has one;
3. a package that asks one of ours at a version the repository no longer has stops the job (none
   does);
4. the database is made again; `sign.sh` keeps a reused signature when it is one of the signing
   subkey, and signs the rest.

When no release can be read (none yet, GitHub unreachable, a signature that is not the
project's), nothing is reused and the repository is published whole, with a warning. The run's
summary lists each package and what was decided.

Nothing installed embeds the commit or the date of the build: the Rust programs carry paths
relative to the workspace and the version of `VERSION` (a new version republishes those that
show it); the boot theme, the splash, the cursors, the icons and the wallpapers are drawn the same
from the same sources. The one exception is on purpose: `BUILD_ID` of os-release, the build's
version that Control Room's About page shows, is in `sherlockos-release`, a 5 KB package
published at every build.

A reused package keeps its old version: `pacman -Syu`, and so `sherlockos-update`, leaves it
alone, and every package that changed still gets a version greater than all before it. Each
release still holds every package (pacman reads one release), so the uploads do not shrink; the
upgrade test (`docs/updates.md`) updates a system to that mixed release, as installed systems
will.

What it would have saved on the last two publications, for an installed system (the packages of
`distro/disk/packages.x86_64` and their dependencies, NVIDIA's aside):

| Publication | Our packages reused | Downloaded by an update | With reuse |
| --- | --- | --- | --- |
| `repo-2026.12.01-1` (after `repo-2026.11.30-7`) | 13 of 24 | 372 MB | 170 MB |
| `repo-2026.12.01-2` (after `repo-2026.12.01-1`) | 6 of 24, and 2 new | 381 MB | 179 MB |

Arch's 8 packages of the kernel set were the same files in all three releases.
The wallpapers (about 200 MB) alone make most of it; every Rust program changed in both, as
`sherlock-ui`, which they all use, did.

By hand, in the Arch container, `just reuse-packages --dry-run` says what it would do with
`distro/output/repo`; `distro/packages/reuse.sh --dry-run` does the same on any machine with
`bsdtar`, `zstd`, `curl` and `gpg`, `REPO_DIR` naming the packages and `REUSE_TAG` an older
release to compare with.

## Moving from the releases of SherlockOS (lot Q-99)

Until 30 November 2026 the job `publish` made `repo-2026.11.30-1`, `repo-2026.11.30-2` and
`repo-current` in the releases of SherlockOS itself. Since lot Q-99 it publishes in
`sherlock-kernel/packages` only, and `sherlockos-update` reads its index there by default
(`docs/updates.md`): nothing on an installed system holds the address but the package and the
mirrorlist the service writes from each new index, so no migration is needed.

The old releases change no more. Once the first publication in `sherlock-kernel/packages` has
passed, the author removes them, by hand: no system follows them, since the `sherlockos-update`
of before did not follow GitHub's redirections and so never read their index.

```sh
for tag in repo-current repo-2026.11.30-1 repo-2026.11.30-2; do
    gh release delete "$tag" -R sherlock-kernel/SherlockOS --cleanup-tag --yes
done
```

## Going back

After a bad release, run the workflow **Repository index** (Actions, `Run workflow`, on `main`)
with the tag of a release still kept, for instance `repo-2026.11.27-3`. It signs an index that
names it, with a new serial: machines stop taking the bad release. A machine that already took it
keeps its packages (pacman does not downgrade on `-Syu`); it goes back with the snapshot taken
before the update (S-19).

The next publication from `main` points the index at the new release again: fix `main` (or revert
the bad commit) before anything else is merged.

## The key

Created by the author on 2026-11-28, as `docs/packages.md` says:

| Key | Fingerprint | Use | Expires | Kept |
| --- | --- | --- | --- | --- |
| Primary, `SherlockOS packages` | `B613F8D08D736C7439BB44E13376EEDF02A88EAA` | Certifies only | Never | Offline, by the author |
| Subkey | `B78B1FCC44AB80E1E53089132F204D6C82D9FDCF` | Signs the packages, the database and the index | **2028-11-27** | Secrets `PACMAN_SIGNING_KEY`, `PACMAN_SIGNING_KEY_ID` |

In `distro/packages/sherlockos-keyring/`:

- `sherlockos.key`: the public key, armored (`gpg --armor --export <primary>`);
- `sherlockos-trusted`: `B613F8D08D736C7439BB44E13376EEDF02A88EAA:4:`, the primary key that
  `pacman-key --populate sherlockos` trusts fully; the recipe refuses a file that does not list
  exactly the primary keys of `sherlockos.key`. The subkey is trusted through it;
- `sherlockos-revoked`: empty; a revoked key's fingerprint goes on a line of its own.

**Before the subkey expires** (from September 2028, at the latest two months before
2028-11-27): after that day pacman refuses everything it signed, and machines that have not
received the new expiry can no longer update. On the author's machine, with the primary key:

```sh
gpg --quick-set-expire B613F8D08D736C7439BB44E13376EEDF02A88EAA 2y B78B1FCC44AB80E1E53089132F204D6C82D9FDCF
gpg --armor --export B613F8D08D736C7439BB44E13376EEDF02A88EAA >distro/packages/sherlockos-keyring/sherlockos.key
```

then `pkgver` of the keyring's `PKGBUILD` set to the day's date, in a pull request: machines take
the new expiry with the next release, signed while the subkey is still valid. A new subkey
instead (`gpg --quick-add-key <primary> ed25519 sign 2y`) also replaces the two secrets, as in
`docs/packages.md`. A stolen subkey is revoked with the primary key, the public key exported
again, its fingerprint added to `sherlockos-revoked`, and a new subkey made.

The variable `REPO_KEEP_RELEASES` (Settings, Secrets and variables, Actions, Variables) keeps
more or fewer than 5 releases of `sherlock-kernel/packages`, 2 at least. No server, no SSH key.

## The token of `sherlock-kernel/packages`

The CI's `GITHUB_TOKEN` writes only the repository whose workflow runs. The job `publish` and the
workflow **Repository index** write the releases of `sherlock-kernel/packages` with the secret
`PACKAGES_TOKEN` of `sherlock-kernel/SherlockOS` (Settings, Secrets and variables, Actions): a
fine-grained personal access token, resource owner `sherlock-kernel`, repository access
`sherlock-kernel/packages` only, permission Contents read and write, nothing else. It is given to
these two jobs alone, through the environment, never printed. Before it expires, a new one
replaces the secret; without it the publication stops, and machines stay on the release they
have.

## Trusting the key on an Arch machine

An installed SherlockOS gets `sherlockos-keyring` from its image. On another Arch machine, the
first time, the key is trusted by hand, then the package keeps it current:

```sh
curl -fsSLO https://raw.githubusercontent.com/sherlock-kernel/SherlockOS/main/distro/packages/sherlockos-keyring/sherlockos.key
gpg --show-keys sherlockos.key                 # compare the fingerprint with the one published
sudo pacman-key --add sherlockos.key
sudo pacman-key --lsign-key <primary fingerprint>
sudo pacman -Sy sherlockos-keyring             # with [sherlockos] in pacman.conf (ADR 0045)
```

`sherlockos-keyring` installs `/usr/share/pacman/keyrings/sherlockos.gpg`, `sherlockos-trusted`
and `sherlockos-revoked`, then runs `pacman-key --populate sherlockos`.

## GitHub's limits

| Limit | Where it matters |
| --- | --- |
| An asset under 2 GiB | Our largest package, the wallpapers, is about 200 MB |
| 1000 assets per release | About 15 packages, two files each, and four for the database |
| Asset names of `A-Za-z0-9._-` | A version with an epoch (`1:2.0`) cannot be published as it is |
| No written limit on a release's size or on downloads | GitHub's acceptable use applies; downloads go through its CDN |
| API requests of a personal access token: 5000 per hour | A publication makes a few dozen |

Each release copies every package, the kernels of ADR 0042 included (about 250 MB): 5 releases
are a few GB on GitHub.

## Tests

`just check-scripts` runs shellcheck on the scripts. In the Arch container, with a throwaway key
and small packages built by `makepkg`:

- `just test-keyring` builds the recipe, checks the files of the package, that `gpgv` checks a
  signature of the subkey with the packaged keyring, and that installing the package makes pacman
  trust the key fully; with the project's key, that its trusted file matches it, that its
  primary key only certifies and its subkey signs and has not expired, and that a trusted file
  that does not match is refused;
- `just test-reuse` publishes a small release and builds new versions of its packages: the one
  that installs the same thing is replaced by the published file and signature, those whose file
  or dependencies changed are kept, as are a new one and one changed at the same version (with a
  warning); `--dry-run` changes nothing; nothing is reused without an index of the key, nor from
  a file the signed database does not name; a signed repository and a dependency on a version not
  kept are refused. Then `sign.sh` keeps the reused signature, and `check-published.sh` accepts
  that mixed release and refuses one that misses a package or holds a wrong signature;
- `just test-publish` runs `publish.sh` against `fake-gh`, which keeps releases in a folder and
  serves the published ones by `file://`: publication, index, removal of old releases and
  drafts, going back, and each refusal; that it publishes to `PACKAGES_REPOSITORY` only, starting
  from an empty repository, and refuses the OS's repository, no repository or no token.

The CI runs them in the job `scripts` of `ci-distro.yml`. Not tried: a real publication on
GitHub, which needs the key.
