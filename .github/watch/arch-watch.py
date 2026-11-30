#!/usr/bin/env python3
"""The weekly watch over Arch's packages (lot Q-06, docs/ci.md).

    arch-watch.py check [--report FILE]   compare our packages at the date of distro/arch/snapshot
                                          with Arch's current repositories and its security
                                          tracker; write the report, exit 0 when it was made
    arch-watch.py --self-test             the checks of this script, offline

Our packages: those named by the images' package lists and the `depends` of our PKGBUILDs, with
everything they depend on at the archive's date. The report says how old that date is, which
advisories of security.archlinux.org Arch has fixed but our date has not, which are still open in
Arch, and which of our packages changed or left Arch since that date. It never changes anything:
moving the date is the weekly pull request of `arch-snapshot.yml`.

Run with `python3 -I`; standard library only. The addresses can be `file://`, for the tests.
"""

import argparse
import contextlib
import datetime
import io
import json
import os
import pathlib
import re
import sys
import tarfile
import tempfile
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[2]
# A generic client name, never a person.
USER_AGENT = "sherlockos-arch-watch (+https://github.com/sherlock-kernel/SherlockOS)"
ARCHIVE = os.environ.get("ARCHIVE_URL", "https://archive.archlinux.org/repos")
MIRROR = os.environ.get("MIRROR_URL", "https://geo.mirror.pkgbuild.com")
TRACKER = os.environ.get("TRACKER_URL", "https://security.archlinux.org/all.json")
REPOSITORIES = ("core", "extra", "multilib")
LISTS = ("distro/image/profile/packages.x86_64", "distro/disk/packages.x86_64")
MAX_DATABASE = 64 * 1024 * 1024
MAX_TRACKER = 32 * 1024 * 1024
# The archive's date is moved every week: twice that, and the report says it is late.
LATE_DAYS = 14
# Past this, the lists of the report are cut: an issue holds 65536 characters.
MAX_ROWS = 150


def get(url, limit):
    request = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(request, timeout=120) as response:
        data = response.read(limit + 1)
    if len(data) > limit:
        raise RuntimeError(f"{url}: more than {limit} bytes")
    return data


# --- Versions, as pacman compares them (alpm's vercmp: epoch, version, release). ---


def _segments(text):
    return re.findall(r"[0-9]+|[A-Za-z]+", text)


def _rpmvercmp(a, b):
    if a == b:
        return 0
    left, right = _segments(a), _segments(b)
    for x, y in zip(left, right):
        if x.isdigit() and y.isdigit():
            x, y = int(x), int(y)
        elif x.isdigit() != y.isdigit():
            # A number is newer than letters.
            return 1 if x.isdigit() else -1
        if x != y:
            return 1 if x > y else -1
    if len(left) == len(right):
        return 0
    # The longer one is newer, unless what it adds starts with letters (1.0a < 1.0).
    longer, sign = (left, 1) if len(left) > len(right) else (right, -1)
    return sign if longer[min(len(left), len(right))].isdigit() else -sign


def _split(version):
    epoch, _, rest = version.rpartition(":") if ":" in version else ("0", "", version)
    upstream, _, release = rest.partition("-")
    return epoch or "0", upstream, release


def vercmp(a, b):
    """-1, 0 or 1, as `vercmp a b` answers."""
    (ea, va, ra), (eb, vb, rb) = _split(a), _split(b)
    for x, y in ((ea, eb), (va, vb)):
        result = _rpmvercmp(x, y)
        if result:
            return result
    # A version without its release equals every release of it.
    return _rpmvercmp(ra, rb) if ra and rb else 0


# --- Databases and our packages. ---


def read_database(data):
    """Each package of a repository database: name, version, base, depends, provides."""
    packages = {}
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:*") as archive:
        for member in archive:
            if not member.isfile() or not member.name.endswith("/desc"):
                continue
            fields, key = {}, None
            for line in archive.extractfile(member).read().decode("utf-8", "replace").splitlines():
                if line.startswith("%") and line.endswith("%"):
                    key = line.strip("%")
                    fields[key] = []
                elif line and key:
                    fields[key].append(line)
            name = fields.get("NAME", [None])[0]
            if name:
                packages[name] = {
                    "version": fields.get("VERSION", [""])[0],
                    "base": fields.get("BASE", [name])[0],
                    "depends": fields.get("DEPENDS", []),
                    "provides": fields.get("PROVIDES", []),
                }
    return packages


def bare(dependency):
    """The name of `foo>=1.2` or `libfoo.so=1-64`."""
    return re.split(r"[<>=]", dependency, maxsplit=1)[0].strip()


def read_list(text):
    return {line.strip() for line in text.splitlines() if line.strip() and not line.startswith("#")}


def read_pkgbuild(text):
    """The `depends` of a PKGBUILD (every package of it), and the names it builds."""
    text = re.sub(r"(?m)#.*$", "", text)
    depends = set()
    for match in re.finditer(r"(?<![A-Za-z_])depends(?:_x86_64)?\+?=\(([^)]*)\)", text):
        depends |= {bare(word.strip("'\"")) for word in match.group(1).split()}
    built = set(re.findall(r"(?m)^package_([A-Za-z0-9@._+-]+)\(\)", text))
    single = re.search(r"(?m)^pkgname=([A-Za-z0-9@._+-]+)\s*$", text)
    if single:
        built.add(single.group(1))
    many = re.search(r"(?m)^pkgname=\(([^)]*)\)", text)
    if many:
        built |= {word.strip("'\"") for word in many.group(1).split()}
    return {name for name in depends if name and "$" not in name}, built


def ours(root):
    """The packages our lists and PKGBUILDs name, and those we build ourselves."""
    named, built = set(), set()
    for path in LISTS:
        named |= read_list((root / path).read_text())
    for pkgbuild in sorted((root / "distro/packages").glob("*/PKGBUILD")):
        depends, names = read_pkgbuild(pkgbuild.read_text())
        named |= depends
        built |= names
    return named - built, built


def closure(names, database):
    """`names` and all they depend on in `database`; those not found stay apart."""
    providers = {}
    for name, package in database.items():
        for provided in package["provides"]:
            providers.setdefault(bare(provided), name)
    found, missing, todo = set(), set(), sorted(names)
    while todo:
        wanted = todo.pop()
        name = wanted if wanted in database else providers.get(wanted)
        if name is None:
            missing.add(wanted)
        elif name not in found:
            found.add(name)
            todo += [bare(d) for d in database[name]["depends"]]
    return found, missing


# --- The advisories. ---


def advisories(groups, packages, snapshot):
    """The groups of the tracker that touch our packages at the snapshot: (fixed, open)."""
    by_base = {}
    for name in packages:
        by_base.setdefault(snapshot[name]["base"], set()).add(name)
    fixed, still_open = [], []
    for group in groups:
        status = group.get("status")
        if status == "Not affected":
            continue
        names = set()
        for name in group.get("packages", []):
            names |= {name} & packages
            names |= by_base.get(name, set())
        for name in sorted(names):
            ours_now = snapshot[name]["version"]
            row = (group, name, ours_now)
            if group.get("fixed"):
                if vercmp(ours_now, group["fixed"]) < 0:
                    fixed.append(row)
            elif status == "Vulnerable" and vercmp(ours_now, group.get("affected") or "0") >= 0:
                still_open.append(row)
    return fixed, still_open


# --- The report. ---


def _rows(rows):
    lines = rows[:MAX_ROWS]
    if len(rows) > MAX_ROWS:
        lines.append(f"\n… and {len(rows) - MAX_ROWS} more.")
    return lines


def _group_row(group, name, version, current):
    cves = ", ".join(group.get("issues", [])[:5])
    if len(group.get("issues", [])) > 5:
        cves += ", …"
    link = f"[{group['name']}](https://security.archlinux.org/{group['name']})"
    return (
        f"| {link} | `{name}` | {group.get('severity', '?')} | {version} | "
        f"{group.get('fixed') or '—'} | {current or 'not in Arch'} | {cves} |"
    )


def report(date, today, snapshot, current, groups, named, missing):
    """The report in Markdown, and whether something in it is to act on."""
    packages = {name for name in snapshot if name in named}
    age = (today - date).days
    fixed, still_open = advisories(groups, packages, snapshot)
    gone = sorted(name for name in packages if name not in current)
    changed = sorted(
        name
        for name in packages
        if name in current and vercmp(snapshot[name]["version"], current[name]["version"]) != 0
    )
    act = bool(fixed or gone or missing or age > LATE_DAYS)
    late = f" — **more than {LATE_DAYS} days late**" if age > LATE_DAYS else ""
    header = "| Group | Package | Severity | Ours | Fixed in | Arch now | Issues |"
    lines = [
        f"Archive date `distro/arch/snapshot`: **{date:%Y/%m/%d}**, {age} days old{late}.",
        f"Our packages at that date: {len(packages)}, of which {len(changed)} have a newer "
        f"version in Arch, {len(gone)} left Arch.",
        "",
        "## Advisories fixed in Arch, not at our date",
        "",
    ]
    if fixed:
        lines += [
            "Moving the archive's date fixes them: merge the pull request of the workflow "
            "`Arch snapshot` once its CI is green, or start it by hand.",
            "",
            header,
            "| --- | --- | --- | --- | --- | --- | --- |",
        ]
        lines += _rows(
            [_group_row(g, n, v, current.get(n, {}).get("version")) for g, n, v in fixed]
        )
    else:
        lines.append("None.")
    lines += ["", "## Advisories open in Arch, no fix yet", ""]
    if still_open:
        lines += [
            "Nothing to do on our side but wait for Arch; some groups of the tracker are old.",
            "",
            "<details><summary>"
            f"{len(still_open)} package(s)</summary>",
            "",
            header,
            "| --- | --- | --- | --- | --- | --- | --- |",
        ]
        lines += _rows(
            [_group_row(g, n, v, current.get(n, {}).get("version")) for g, n, v in still_open]
        )
        lines += ["", "</details>"]
    else:
        lines.append("None.")
    if gone or missing:
        lines += ["", "## Named by us, not found", ""]
        lines += [f"- `{name}`: in Arch at our date, no longer now" for name in gone]
        lines += [
            f"- `{name}`: named by a package list or a PKGBUILD, not in Arch at our date"
            for name in sorted(missing)
        ]
    lines += ["", "## Newer in Arch than at our date", ""]
    if changed:
        lines += [f"<details><summary>{len(changed)} package(s)</summary>", ""]
        lines += [
            "| Package | Ours | Arch now |",
            "| --- | --- | --- |",
        ]
        lines += _rows(
            [
                f"| `{n}` | {snapshot[n]['version']} | {current[n]['version']} |"
                for n in changed
            ]
        )
        lines += ["", "</details>"]
    else:
        lines.append("None.")
    return "\n".join(lines) + "\n", act


def snapshot_date(root):
    for line in (root / "distro/arch/snapshot").read_text().splitlines():
        if line and not line.startswith("#"):
            return datetime.datetime.strptime(line.strip(), "%Y/%m/%d").date()
    raise RuntimeError("distro/arch/snapshot holds no date")


def databases(base):
    merged = {}
    for repository in REPOSITORIES:
        url = f"{base}/{repository}/os/x86_64/{repository}.db"
        for name, package in read_database(get(url, MAX_DATABASE)).items():
            merged.setdefault(name, package)
    return merged


def check(root, report_path, act_path, today):
    date = snapshot_date(root)
    named, _ = ours(root)
    snapshot = databases(f"{ARCHIVE}/{date:%Y/%m/%d}")
    current = databases(MIRROR)
    groups = json.loads(get(TRACKER, MAX_TRACKER))
    packages, missing = closure(named, snapshot)
    text, act = report(date, today, snapshot, current, groups, packages, missing)
    print(text)
    if report_path:
        pathlib.Path(report_path).write_text(text)
    if act_path:
        pathlib.Path(act_path).write_text("yes\n" if act else "no\n")
    return 0


# --- The self-test. ---


def _database(packages):
    """A repository database as repo-add writes it, gzip tar of `<name>-<version>/desc`."""
    data = io.BytesIO()
    with tarfile.open(fileobj=data, mode="w:gz") as archive:
        for name, (version, depends, provides) in packages.items():
            text = f"%NAME%\n{name}\n\n%BASE%\n{name}\n\n%VERSION%\n{version}\n\n"
            if depends:
                text += "%DEPENDS%\n" + "\n".join(depends) + "\n\n"
            if provides:
                text += "%PROVIDES%\n" + "\n".join(provides) + "\n\n"
            body = text.encode()
            member = tarfile.TarInfo(f"{name}-{version}/desc")
            member.size = len(body)
            archive.addfile(member, io.BytesIO(body))
    return data.getvalue()


def self_test():
    failures = []

    def expect(what, got, wanted):
        if got != wanted:
            failures.append(f"{what}: {got!r}, expected {wanted!r}")

    for a, b, wanted in [
        ("1.0-1", "1.0-1", 0),
        ("1.0-1", "1.0-2", -1),
        ("1.1-1", "1.0-9", 1),
        ("1.10-1", "1.9-1", 1),
        ("1.0a-1", "1.0-1", -1),
        ("1.0.1-1", "1.0-1", 1),
        ("2:1.0-1", "9.0-1", 1),
        ("1:2.06-5", "2:2.06-5", -1),
        ("6.17.8.arch1-1", "6.17.10.arch1-1", -1),
        ("1.0", "1.0-3", 0),
        ("20261124-1", "20261201-1", -1),
    ]:
        expect(f"vercmp {a} {b}", vercmp(a, b), wanted)

    pkgbuild = """
pkgname=(foo-shell foo-desktop)
makedepends=(rust cargo)
package_foo-shell() {
  depends=(glibc 'mesa>=24' foo-desktop)  # a comment (not-a-package)
  optdepends=('flatpak: apps')
}
package_foo-desktop() {
  depends=(
    pipewire
    # a comment line
    "kitty"
  )
}
"""
    depends, built = read_pkgbuild(pkgbuild)
    expect("depends", depends, {"glibc", "mesa", "foo-desktop", "pipewire", "kitty"})
    expect("built", built, {"foo-shell", "foo-desktop"})
    expect("single", read_pkgbuild("pkgname=bar\ndepends=(bash)\n"), ({"bash"}, {"bar"}))

    snapshot = read_database(
        _database(
            {
                "glibc": ("2.42-1", [], ["libc.so=6-64"]),
                "mesa": ("1:25.0-1", ["libdrm>=2.4", "libc.so"], []),
                "libdrm": ("2.4.120-1", ["glibc"], []),
                "pipewire": ("1.4-1", ["glibc"], []),
                "kitty": ("0.40-1", ["python"], []),
                "python": ("3.13.1-1", ["glibc"], []),
                "gone-pkg": ("1.0-1", [], []),
                "unrelated": ("1.0-1", [], []),
            }
        )
    )
    expect("mesa read", snapshot["mesa"]["version"], "1:25.0-1")
    named = {"glibc", "mesa", "pipewire", "kitty", "gone-pkg", "nowhere"}
    packages, missing = closure(named, snapshot)
    expect("closure", packages, set(snapshot) - {"unrelated"})
    expect("missing", missing, {"nowhere"})

    current = dict(snapshot)
    current["python"] = dict(snapshot["python"], version="3.13.2-1")
    current.pop("gone-pkg")
    groups = [
        # Fixed after our date: to act on.
        {"name": "AVG-1", "packages": ["python"], "status": "Fixed", "severity": "High",
         "affected": "3.13.0-1", "fixed": "3.13.2-1", "issues": ["CVE-1"]},
        # Fixed before our date: nothing.
        {"name": "AVG-2", "packages": ["glibc"], "status": "Fixed", "severity": "High",
         "affected": "2.40-1", "fixed": "2.41-1", "issues": ["CVE-2"]},
        # Open in Arch, no fix.
        {"name": "AVG-3", "packages": ["libdrm"], "status": "Vulnerable", "severity": "Low",
         "affected": "2.4.100-1", "fixed": None, "issues": ["CVE-3"]},
        # Not a package of ours, or not affected.
        {"name": "AVG-4", "packages": ["unrelated"], "status": "Vulnerable", "severity": "High",
         "affected": "0.1-1", "fixed": None, "issues": []},
        {"name": "AVG-5", "packages": ["mesa"], "status": "Not affected", "severity": "Low",
         "affected": "1:25.0-1", "fixed": None, "issues": []},
    ]
    fixed, still_open = advisories(groups, packages, snapshot)
    expect("fixed", [(g["name"], n) for g, n, _ in fixed], [("AVG-1", "python")])
    expect("open", [(g["name"], n) for g, n, _ in still_open], [("AVG-3", "libdrm")])

    date, today = datetime.date(2026, 11, 1), datetime.date(2026, 11, 30)
    text, act = report(date, today, snapshot, current, groups, packages, missing)
    expect("to act on", act, True)
    for wanted in ["29 days old", "more than 14 days late", "[AVG-1]", "`python`", "3.13.2-1",
                   "[AVG-3]", "`gone-pkg`: in Arch at our date", "`nowhere`: named by"]:
        if wanted not in text:
            failures.append(f"report lacks {wanted!r}")
    if "AVG-2" in text or "AVG-4" in text or "AVG-5" in text:
        failures.append("report names an advisory that is not ours")
    same = {name: snapshot[name] for name in packages}
    quiet, act = report(today, today, same, same, groups[1:2], packages, set())
    expect("nothing to act on", act, False)
    if "None." not in quiet:
        failures.append("a quiet report says None")

    # The whole check, against a fake archive, mirror and tracker by file://.
    with tempfile.TemporaryDirectory() as temp:
        temp = pathlib.Path(temp)
        for path, text in [
            ("distro/arch/snapshot", "# The date\n2026/11/01\n"),
            (LISTS[0], "# a comment\nglibc\nfoo-desktop\n"),
            (LISTS[1], "pipewire\n"),
            ("distro/packages/foo/PKGBUILD", pkgbuild),
        ]:
            (temp / path).parent.mkdir(parents=True, exist_ok=True)
            (temp / path).write_text(text)
        for base, packages_then in (("archive/2026/11/01", snapshot), ("mirror", current)):
            data = _database({n: (p["version"], p["depends"], p["provides"])
                              for n, p in packages_then.items()})
            for repository in REPOSITORIES:
                folder = temp / base / repository / "os/x86_64"
                folder.mkdir(parents=True)
                (folder / f"{repository}.db").write_bytes(data if repository == "core" else
                                                          _database({}))
        (temp / "all.json").write_text(json.dumps(groups))
        global ARCHIVE, MIRROR, TRACKER
        saved = ARCHIVE, MIRROR, TRACKER
        ARCHIVE, MIRROR, TRACKER = (f"file://{temp}/archive", f"file://{temp}/mirror",
                                    f"file://{temp}/all.json")
        try:
            with contextlib.redirect_stdout(io.StringIO()):
                check(temp, temp / "report.md", temp / "act", today)
        finally:
            ARCHIVE, MIRROR, TRACKER = saved
        text = (temp / "report.md").read_text()
        expect("check, to act on", (temp / "act").read_text(), "yes\n")
        for wanted in ["2026/11/01", "[AVG-1]", "| `python` | 3.13.1-1 | 3.13.2-1 |"]:
            if wanted not in text:
                failures.append(f"check report lacks {wanted!r}")

    for failure in failures:
        print(f"FAIL {failure}", file=sys.stderr)
    print(f"arch-watch self-test: {'failed' if failures else 'ok'}")
    return 1 if failures else 0


def main():
    if sys.argv[1:] == ["--self-test"]:
        return self_test()
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = parser.add_subparsers(dest="command", required=True)
    checking = sub.add_parser("check")
    checking.add_argument("--report", help="where to write the report, in Markdown")
    checking.add_argument("--act", help="where to write yes when something is to act on, or no")
    args = parser.parse_args()
    today = datetime.datetime.now(datetime.timezone.utc).date()
    return check(ROOT, args.report, args.act, today)


if __name__ == "__main__":
    sys.exit(main())
