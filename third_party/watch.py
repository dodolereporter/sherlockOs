#!/usr/bin/env python3
"""The watch over the crates vendored and patched in third_party/ (lot Q-85, docs/third-party.md).

    watch.py check [--report FILE]   compare each crate with the latest release on crates.io;
                                     write a report when one is newer, exit 0 either way
    watch.py diff CRATE              our patches: diff -ru between the published crate of the
                                     vendored version and third_party/CRATE

Each patch of ours has a marker: a text that only our patch puts in the crate. A newer release
that carries the marker carries the patch (upstream took it: our folder may go); one that does
not needs the patch again. Run with `python3 -I`; standard library only.
"""

import argparse
import io
import json
import pathlib
import re
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent
# A generic client name: crates.io asks automated clients to name themselves, never a person.
USER_AGENT = "sherlockos-third-party-watch (+https://github.com/sherlock-kernel/SherlockOS)"
API = "https://crates.io/api/v1/crates"
MAX_CRATE = 64 * 1024 * 1024

# Our patches, by crate: what they do, the file and the text only they put there, where they
# were proposed upstream (None: kept as ours).
PATCHES = {
    "iced_exwlshell": [
        {
            "what": "IcedNewPopupSettings::grab: a popup without xdg_popup.grab (E-02c)",
            "file": "src/actions.rs",
            "marker": r"pub grab: bool",
            "upstream": "waycrate/exwlshelleventloop#459 (merged)",
        },
        {
            "what": "set_text_clipboard and TextClipboard: the text clipboard on the runtime's connection (Q-63)",
            "file": "src/lib.rs",
            "marker": r"fn set_text_clipboard",
            "upstream": None,
        },
    ],
    "iced_wgpu": [
        {
            "what": "Continuous corners in quad.wgsl (UI-14b)",
            "file": "src/shader/quad.wgsl",
            "marker": r"CORNER_SMOOTHING",
            "upstream": None,
        },
    ],
    "iced_tiny_skia": [
        {
            "what": "Continuous corners in engine.rs (UI-14b)",
            "file": "src/engine.rs",
            "marker": r"CORNER_SMOOTHING",
            "upstream": None,
        },
    ],
    "swash": [
        {
            "what": "ScalerBuilder::new clears the context's variation coordinates (Q-158)",
            "file": "src/scale/mod.rs",
            "marker": r"context\.coords\.clear\(\)",
            "upstream": None,
        },
    ],
}

CHANGELOGS = {
    "iced_exwlshell": "https://github.com/waycrate/exwlshelleventloop/releases",
    "iced_wgpu": "https://github.com/iced-rs/iced/blob/master/CHANGELOG.md",
    "iced_tiny_skia": "https://github.com/iced-rs/iced/blob/master/CHANGELOG.md",
    "swash": "https://github.com/dfrg/swash/releases",
}


def get(url, limit):
    request = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(request, timeout=60) as response:
        data = response.read(limit + 1)
    if len(data) > limit:
        raise RuntimeError(f"{url}: more than {limit} bytes")
    return data


def vendored():
    """Each vendored crate: its name and version, from its Cargo.toml."""
    for manifest in sorted(ROOT.glob("*/Cargo.toml")):
        package = tomllib.loads(manifest.read_text())["package"]
        yield package["name"], package["version"], manifest.parent


def latest(name):
    crate = json.loads(get(f"{API}/{name}", 4 * 1024 * 1024))["crate"]
    return crate.get("max_stable_version") or crate["max_version"]


def key(version):
    return tuple(int(n) for n in re.findall(r"\d+", version.split("-")[0])[:3])


def fetch(name, version, into):
    """Extracts the published crate `name` `version` into `into`; returns its folder."""
    data = get(f"{API}/{name}/{version}/download", MAX_CRATE)
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as archive:
        archive.extractall(into, filter="data")
    return pathlib.Path(into) / f"{name}-{version}"


def check(report):
    lines = []
    for name, version, _ in vendored():
        newest = latest(name)
        print(f"{name}: vendored {version}, published {newest}")
        if key(newest) <= key(version):
            continue
        lines += [
            f"## {name} {version} → {newest}",
            "",
            f"- Changelog: {CHANGELOGS.get(name, f'https://crates.io/crates/{name}/versions')}",
            f"- Our patches: `third_party/{name}/SHERLOCKOS.md`; `just third-party-diff {name}`",
            "",
            "| Patch | Upstream | In the new release |",
            "| --- | --- | --- |",
        ]
        with tempfile.TemporaryDirectory() as temp:
            folder = fetch(name, newest, temp)
            for patch in PATCHES.get(name, []):
                path = folder / patch["file"]
                text = path.read_text(errors="replace") if path.is_file() else ""
                carried = re.search(patch["marker"], text) is not None
                state = (
                    "carried: our patch is no longer needed"
                    if carried
                    else "missing: apply our patch again"
                )
                lines.append(f"| {patch['what']} | {patch['upstream'] or 'ours'} | {state} |")
        lines.append("")
    if lines and report:
        pathlib.Path(report).write_text("\n".join(lines))
    if not lines:
        print("nothing new")
    return 0


def diff(name):
    for crate, version, folder in vendored():
        if crate == name:
            with tempfile.TemporaryDirectory() as temp:
                published = fetch(name, version, temp)
                command = [
                    "diff", "-ru",
                    "--exclude=SHERLOCKOS.md", "--exclude=.cargo_vcs_info.json",
                    str(published), str(folder),
                ]
                # 1: they differ, which is what is asked; 2: trouble.
                return 0 if subprocess.run(command).returncode in (0, 1) else 2
    known = ", ".join(crate for crate, _, _ in vendored())
    print(f"no crate {name} in third_party/ (known: {known})", file=sys.stderr)
    return 2


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = parser.add_subparsers(dest="command", required=True)
    checking = sub.add_parser("check")
    checking.add_argument("--report")
    diffing = sub.add_parser("diff")
    diffing.add_argument("crate")
    args = parser.parse_args()
    if args.command == "check":
        return check(args.report)
    return diff(args.crate)


if __name__ == "__main__":
    sys.exit(main())
