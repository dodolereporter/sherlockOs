# Publishing the [sherlockos] repository

The signed `[sherlockos]` pacman repository (`docs/packages.md`) is published as the assets of
GitHub releases, behind a signed index that installed systems follow (ADR 0045). Lot S-12b brings
the key to installed systems, in the `sherlockos-keyring` package; lot S-12c publishes.

## Layout

| Path | Content |
| --- | --- |
| `distro/packages/sherlockos-keyring/` | The recipe of `sherlockos-keyring`; the public key goes in `sherlockos.key` |
| `distro/packages/build-any.sh` | Builds `sherlockos-keyring` (and `sherlockos-update`, `docs/updates.md`) into `distro/output/repo`, after `build.sh` (`just packages`) |
| `distro/packages/publish.sh` | Publishes `distro/output/repo` as a release, points the index at it, removes old releases |
| `distro/packages/tests/` | `test-keyring.sh`, `test-publish.sh` with a fake `gh`, and `fake-repo.sh`: a throwaway key, small packages, a signed repository |
| `.github/workflows/repo-point.yml` | Points the index at an older release, by hand |

Without `sherlockos.key`, `build-any.sh` builds no keyring and says so; a repository without
`sherlockos-keyring` is never published.

On `main`, once `sign.sh` has signed, `test-signed-repo.sh` (`just test-signed-repo`) trusts the
key as a new machine does, then checks that pacman accepts the database, installs
`sherlockos-keyring` from it, and that every package is signed by the project's key: the CI
stops there otherwise.

## On GitHub

The releases of versions (`v2027.0.0-beta.1`…, with the ISO) are another kind, never removed:
`docs/releases.md`. `publish.sh` only removes `repo-*` releases.

| Release | Content | Changes |
| --- | --- | --- |
| `repo-2026.11.28-1`, `-2`… | `sherlockos.db`, `sherlockos.files`, every package, each with its `.sig` | Never, once published |
| `repo-current` | `sherlockos-index.asc` | Its one asset, at each publication |

The index, clear-signed by the project's key:

```text
format=1
serial=20261128153000
tag=repo-2026.11.28-1
commit=<the commit the repository was built from>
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
Server = https://github.com/dodolereporter/sherlockOs/releases/download/repo-2026.11.28-1
# sherlockos-mirrors/arch
Server = https://archive.archlinux.org/repos/2026/11/27/$repo/os/$arch
```

The update service (S-19) checks the index's signature and that its `serial` is greater than the
last one it took, then replaces the mirrorlist; pacman then reads one release from start to end.

## In the CI

Job `publish` of `.github/workflows/ci-distro.yml`, after `scripts`, `packages`, `image` (which
also builds and boots the disk) and `install`:

- only on `main`, on a push or by hand (not the Monday rebuild, which would publish the same
  versions again);
- only when `packages` signed the repository (the `sherlockos-repo` artifact, never
  `sherlockos-repo-development`), and the install key, the installation and the disk of an
  installed system built from it booted to `BOOT-OK`;
- with `contents: write` for this job alone; the signing subkey is given to the step that signs.

`publish.sh release`:

1. refuses a development build, a repository without `sherlockos-keyring`, an unsigned package,
   a signature that is not the project's key, an asset name GitHub would change, an asset of
   2 GiB or more, more than 1000 assets;
2. removes a draft left by a stopped run;
3. creates `repo-<date>-<n>` as a draft, uploads the assets, publishes it, and downloads
   `sherlockos.db` back from the public address to compare it;
4. signs a new index and replaces it in `repo-current` (created the first time);
5. removes the dated releases beyond the `REPO_KEEP_RELEASES` last ones (5 by default, a variable
   of the repository), never the one the index names.

A run stopped at any point leaves the clients on a complete release: before step 4 the index
still names the previous one; during it, the index is missing for a moment and clients keep their
release.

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
more or fewer than 5 releases, 2 at least. Nothing else is needed: no server, no SSH key; the
CI's `GITHUB_TOKEN` publishes.

## Trusting the key on an Arch machine

An installed SherlockOS gets `sherlockos-keyring` from its image. On another Arch machine, the
first time, the key is trusted by hand, then the package keeps it current:

```sh
curl -fsSLO https://raw.githubusercontent.com/dodolereporter/sherlockOs/main/distro/packages/sherlockos-keyring/sherlockos.key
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
| API requests of `GITHUB_TOKEN`: 1000 per hour per repository | A publication makes a few dozen |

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
- `just test-publish` runs `publish.sh` against `fake-gh`, which keeps releases in a folder and
  serves the published ones by `file://`: publication, index, removal of old releases and
  drafts, going back, and each refusal.

The CI runs them in the job `scripts` of `ci-distro.yml`. Not tried: a real publication on
GitHub, which needs the key.
