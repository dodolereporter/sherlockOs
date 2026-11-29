# Publishing the [sherlockos] repository

The signed `[sherlockos]` pacman repository (`docs/packages.md`) is published as the assets of
GitHub releases, behind a signed index that installed systems follow (ADR 0045). Lot S-12b brings
the key to installed systems, in the `sherlockos-keyring` package; lot S-12c publishes.

## Layout

| Path | Content |
| --- | --- |
| `distro/packages/sherlockos-keyring/` | The recipe of `sherlockos-keyring`; the public key goes in `sherlockos.key` |
| `distro/packages/build-keyring.sh` | Builds `sherlockos-keyring` into `distro/output/repo`, after `build.sh` (`just packages`) |
| `distro/packages/tests/` | `test-keyring.sh`, and `fake-repo.sh`: a throwaway key, small packages, a signed repository |

Without `sherlockos.key`, `build-keyring.sh` builds nothing and says so; a repository without
`sherlockos-keyring` is never published.

On `main`, once `sign.sh` has signed, `test-signed-repo.sh` (`just test-signed-repo`) trusts the
key as a new machine does, then checks that pacman accepts the database, installs
`sherlockos-keyring` from it, and that every package is signed by the project's key: the CI
stops there otherwise.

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

## Tests

`just check-scripts` runs shellcheck on the scripts. `just test-keyring` builds the recipe with a
throwaway key in the Arch container, checks the files of the package, that `gpgv` checks a
signature of the subkey with the packaged keyring, and that installing the package makes pacman
trust the key fully; with the project's key, that its trusted file matches it, that its
primary key only certifies and its subkey signs and has not expired, and that a trusted file
that does not match is refused. The CI runs both in the job `scripts` of `ci-distro.yml`.
