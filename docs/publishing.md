# Publishing the [sherlockos] repository

The signed `[sherlockos]` pacman repository (`docs/packages.md`) is published as the assets of
GitHub releases, behind a signed index that installed systems follow (ADR 0044). Lot S-12b brings
the key to installed systems, in the `sherlockos-keyring` package; lot S-12c publishes.

## Layout

| Path | Content |
| --- | --- |
| `distro/packages/sherlockos-keyring/` | The recipe of `sherlockos-keyring`; the public key goes in `sherlockos.asc` |
| `distro/packages/build-keyring.sh` | Builds `sherlockos-keyring` into `distro/output/repo`, after `build.sh` (`just packages`) |
| `distro/packages/tests/` | `test-keyring.sh`, and `fake-repo.sh`: a throwaway key, small packages, a signed repository |

Without `sherlockos.asc`, `build-keyring.sh` builds nothing and says so; a repository without
`sherlockos-keyring` is never published.

## What the author does

1. The key, as `docs/packages.md` says (primary key offline, signing subkey in the secrets
   `PACMAN_SIGNING_KEY` and `PACMAN_SIGNING_KEY_ID`).
2. The public key in the repository, in a pull request:

   ```sh
   gpg --armor --export <primary fingerprint> >distro/packages/sherlockos-keyring/sherlockos.asc
   ```

   and `pkgver` of `distro/packages/sherlockos-keyring/PKGBUILD` set to the day's date. The same
   when a subkey is added or revoked: installed systems take the new keys with their next update.

## Trusting the key on an Arch machine

An installed SherlockOS gets `sherlockos-keyring` from its image. On another Arch machine, the
first time, the key is trusted by hand, then the package keeps it current:

```sh
curl -fsSLO https://raw.githubusercontent.com/dodolereporter/sherlockOs/main/distro/packages/sherlockos-keyring/sherlockos.asc
gpg --show-keys sherlockos.asc                 # compare the fingerprint with the one published
sudo pacman-key --add sherlockos.asc
sudo pacman-key --lsign-key <primary fingerprint>
sudo pacman -Sy sherlockos-keyring             # with [sherlockos] in pacman.conf (ADR 0044)
```

`sherlockos-keyring` installs `/usr/share/pacman/keyrings/sherlockos.gpg`, `sherlockos-trusted`
and `sherlockos-revoked`, then runs `pacman-key --populate sherlockos`.

## Tests

`just check-scripts` runs shellcheck on the scripts. `just test-keyring` builds the recipe with a
throwaway key in the Arch container, checks the files of the package, that `gpgv` checks a
signature of the subkey with the packaged keyring, and that installing the package makes pacman
trust the key fully. The CI runs both in the job `scripts` of `ci-distro.yml`.
