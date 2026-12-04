//! Steam's `appcache/appinfo.vdf`: what the client knows of every app it has seen, in Valve's
//! binary KeyValues (versions 27, 28 and 29). Only the apps asked for are decoded, the others
//! skipped by their size: the file holds tens of thousands of them.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use crate::vdf::Vdf;

/// An app's entry beyond this is not one of Steam's.
const MAX_ENTRY: u32 = 64 * 1024 * 1024;
/// Strings of version 29's table, and a string's length, at most.
const MAX_STRINGS: u32 = 4_000_000;
const MAX_STRING: usize = 64 * 1024;
const MAX_DEPTH: usize = 32;

/// What the Games interface takes of an app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    pub name: String,
    /// `game`, `tool`, `application`, `dlc`, `demo`… in lower case.
    pub kind: String,
    /// The folder under `steamapps/common` the client installs it in.
    pub installdir: Option<String>,
    /// About how many bytes it takes once installed: its depots for Linux when it has some,
    /// for Windows (Proton) otherwise, in English or for every language, without DLC.
    pub size: Option<u64>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot read {path}: {source}")]
    Read {
        path: String,
        source: std::io::Error,
    },
    #[error("{0} is not an appinfo.vdf this reader knows")]
    Format(String),
}

fn u32_of(reader: &mut impl Read) -> std::io::Result<u32> {
    let mut bytes = [0; 4];
    reader.read_exact(&mut bytes)?;
    Ok(u32::from_le_bytes(bytes))
}

/// The apps of `wanted` found in the file at `path`.
pub fn read(path: &Path, wanted: &BTreeSet<u32>) -> Result<BTreeMap<u32, App>, Error> {
    let error = |source| Error::Read {
        path: path.display().to_string(),
        source,
    };
    let format = || Error::Format(path.display().to_string());
    let mut reader = BufReader::new(File::open(path).map_err(error)?);
    let version = match u32_of(&mut reader).map_err(error)? {
        0x0756_4427 => 27,
        0x0756_4428 => 28,
        0x0756_4429 => 29,
        _ => return Err(format()),
    };
    let _universe = u32_of(&mut reader).map_err(error)?;
    let strings = if version >= 29 {
        let mut offset = [0; 8];
        reader.read_exact(&mut offset).map_err(error)?;
        let offset = u64::from_le_bytes(offset);
        let start = reader.stream_position().map_err(error)?;
        reader.seek(SeekFrom::Start(offset)).map_err(error)?;
        let table = string_table(&mut reader).ok_or_else(format)?;
        reader.seek(SeekFrom::Start(start)).map_err(error)?;
        Some(table)
    } else {
        None
    };
    // What precedes the KeyValues in an entry: its state, last change, token, text checksum,
    // change number, and from version 28 the binary checksum.
    let header = if version >= 28 { 60 } else { 40 };
    let mut apps = BTreeMap::new();
    loop {
        let appid = u32_of(&mut reader).map_err(error)?;
        if appid == 0 || apps.len() == wanted.len() {
            break;
        }
        let size = u32_of(&mut reader).map_err(error)?;
        if size > MAX_ENTRY {
            return Err(format());
        }
        if !wanted.contains(&appid) {
            reader
                .seek(SeekFrom::Current(i64::from(size)))
                .map_err(error)?;
            continue;
        }
        let mut entry = vec![0; size as usize];
        reader.read_exact(&mut entry).map_err(error)?;
        let Some(data) = entry.get(header..) else {
            continue;
        };
        let mut cursor = Cursor {
            data,
            at: 0,
            strings: strings.as_deref(),
        };
        if let Some(app) = cursor.map(0).as_ref().and_then(app) {
            apps.insert(appid, app);
        }
    }
    Ok(apps)
}

fn app(root: &Vdf) -> Option<App> {
    let info = &root.entries().first()?.1;
    Some(App {
        name: info.text_at(&["common", "name"])?.to_owned(),
        kind: info
            .text_at(&["common", "type"])
            .unwrap_or_default()
            .to_lowercase(),
        installdir: info
            .text_at(&["config", "installdir"])
            .filter(|d| !d.is_empty())
            .map(str::to_owned),
        size: info.get("depots").and_then(size),
    })
}

/// The size of the depots a Proton or native install downloads (see `App::size`).
fn size(depots: &Vdf) -> Option<u64> {
    let mut found: Vec<(String, u64)> = Vec::new();
    for (key, depot) in depots.entries() {
        if key.parse::<u32>().is_err() || depot.get("dlcappid").is_some() {
            continue;
        }
        let language = depot.text_at(&["config", "language"]).unwrap_or_default();
        if !(language.is_empty() || language == "english") {
            continue;
        }
        let Some(bytes) = depot.number_at(&["manifests", "public", "size"]) else {
            continue;
        };
        let os = depot.text_at(&["config", "oslist"]).unwrap_or_default();
        found.push((os.to_lowercase(), bytes));
    }
    let target = if found.iter().any(|(os, _)| os.contains("linux")) {
        "linux"
    } else {
        "windows"
    };
    let total: u64 = found
        .iter()
        .filter(|(os, _)| os.is_empty() || os.contains(target))
        .map(|(_, bytes)| bytes)
        .sum();
    (total > 0).then_some(total)
}

fn string_table(reader: &mut impl BufRead) -> Option<Vec<String>> {
    let count = u32_of(reader).ok()?;
    if count > MAX_STRINGS {
        return None;
    }
    let mut strings = Vec::with_capacity(count.min(65_536) as usize);
    let mut word = Vec::new();
    for _ in 0..count {
        word.clear();
        let read = reader
            .by_ref()
            .take(MAX_STRING as u64 + 1)
            .read_until(0, &mut word)
            .ok()?;
        if word.pop() != Some(0) || read > MAX_STRING + 1 {
            return None;
        }
        strings.push(String::from_utf8_lossy(&word).into_owned());
    }
    Some(strings)
}

struct Cursor<'a> {
    data: &'a [u8],
    at: usize,
    /// Version 29's keys are indices in this table.
    strings: Option<&'a [String]>,
}

impl Cursor<'_> {
    fn bytes(&mut self, n: usize) -> Option<&[u8]> {
        let slice = self.data.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(slice)
    }

    fn byte(&mut self) -> Option<u8> {
        self.bytes(1).map(|b| b[0])
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.bytes(4)?.try_into().ok()?))
    }

    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.bytes(8)?.try_into().ok()?))
    }

    fn text(&mut self) -> Option<String> {
        let rest = self.data.get(self.at..)?;
        let end = rest.iter().position(|&b| b == 0)?;
        let text = String::from_utf8_lossy(&rest[..end]).into_owned();
        self.at += end + 1;
        Some(text)
    }

    fn wide(&mut self) -> Option<String> {
        let mut units = Vec::new();
        loop {
            let unit = u16::from_le_bytes(self.bytes(2)?.try_into().ok()?);
            if unit == 0 {
                return Some(String::from_utf16_lossy(&units));
            }
            units.push(unit);
        }
    }

    fn key(&mut self) -> Option<String> {
        match self.strings {
            Some(table) => table.get(self.u32()? as usize).cloned(),
            None => self.text(),
        }
    }

    fn map(&mut self, depth: usize) -> Option<Vdf> {
        if depth > MAX_DEPTH {
            return None;
        }
        let mut entries = Vec::new();
        loop {
            let kind = self.byte()?;
            if kind == 0x08 || kind == 0x0B {
                return Some(Vdf::Map(entries));
            }
            let key = self.key()?;
            let value = match kind {
                0x00 => self.map(depth + 1)?,
                0x01 => Vdf::Text(self.text()?),
                0x02 | 0x04 | 0x06 => Vdf::Text((self.u32()? as i32).to_string()),
                0x03 => Vdf::Text(f32::from_bits(self.u32()?).to_string()),
                0x05 => Vdf::Text(self.wide()?),
                0x07 => Vdf::Text(self.u64()?.to_string()),
                0x0A => Vdf::Text((self.u64()? as i64).to_string()),
                _ => return None,
            };
            entries.push((key, value));
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// One app's entry, its KeyValues keys written as `key` does.
    fn entry(appid: u32, version: u32, kv: &[u8]) -> Vec<u8> {
        let header = if version >= 28 { 60 } else { 40 };
        let mut out = appid.to_le_bytes().to_vec();
        out.extend(((header + kv.len()) as u32).to_le_bytes());
        out.extend(vec![0u8; header]);
        out.extend(kv);
        out
    }

    /// An `appinfo.vdf` of the given version with games `(appid, name, type, installdir)`.
    pub(crate) fn file(version: u32, apps: &[(u32, &str, &str, &str)]) -> Vec<u8> {
        let mut table: Vec<String> = Vec::new();
        let mut key = |name: &str, out: &mut Vec<u8>| {
            if version >= 29 {
                let index = table.iter().position(|t| t == name).unwrap_or_else(|| {
                    table.push(name.to_owned());
                    table.len() - 1
                });
                out.extend((index as u32).to_le_bytes());
            } else {
                out.extend(name.as_bytes());
                out.push(0);
            }
        };
        let mut body = Vec::new();
        for (appid, name, kind, dir) in apps {
            let mut kv = Vec::new();
            kv.push(0x00);
            key("appinfo", &mut kv);
            kv.push(0x02);
            key("appid", &mut kv);
            kv.extend(appid.to_le_bytes());
            kv.push(0x00);
            key("common", &mut kv);
            for (k, v) in [("name", *name), ("type", *kind)] {
                kv.push(0x01);
                key(k, &mut kv);
                kv.extend(v.as_bytes());
                kv.push(0);
            }
            kv.push(0x07);
            key("gameid", &mut kv);
            kv.extend(u64::from(*appid).to_le_bytes());
            kv.push(0x08);
            kv.push(0x00);
            key("config", &mut kv);
            kv.push(0x01);
            key("installdir", &mut kv);
            kv.extend(dir.as_bytes());
            kv.push(0);
            kv.extend([0x08, 0x08, 0x08]);
            body.extend(entry(*appid, version, &kv));
        }
        body.extend(0u32.to_le_bytes());
        let magic: u32 = 0x0756_4400 + 0x27 + (version - 27);
        let mut out = magic.to_le_bytes().to_vec();
        out.extend(1u32.to_le_bytes());
        if version >= 29 {
            let offset = 16 + body.len() as u64;
            out.extend(offset.to_le_bytes());
            out.extend(body);
            out.extend((table.len() as u32).to_le_bytes());
            for name in &table {
                out.extend(name.as_bytes());
                out.push(0);
            }
        } else {
            out.extend(body);
        }
        out
    }

    fn read_version(version: u32) {
        let dir =
            std::env::temp_dir().join(format!("games-appinfo-{version}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("appinfo.vdf");
        let apps = [
            (10, "Counter-Strike", "Game", "Half-Life"),
            (1363080, "Manor Lords", "Game", "Manor Lords"),
            (
                1493710,
                "Proton Experimental",
                "Tool",
                "Proton - Experimental",
            ),
        ];
        std::fs::write(&path, file(version, &apps)).unwrap();
        let wanted = BTreeSet::from([1363080, 1493710, 7]);
        let found = read(&path, &wanted).unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(
            found[&1363080],
            App {
                name: "Manor Lords".into(),
                kind: "game".into(),
                installdir: Some("Manor Lords".into()),
                size: None,
            }
        );
        assert_eq!(found[&1493710].kind, "tool");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn reads_versions_27_28_29() {
        read_version(27);
        read_version(28);
        read_version(29);
    }

    #[test]
    fn sizes_the_depots_of_a_proton_or_native_install() {
        let depot = |os: &str, language: &str, bytes: &str, dlc: bool| {
            let mut entries = vec![
                (
                    "config".to_owned(),
                    Vdf::Map(vec![
                        ("oslist".into(), Vdf::Text(os.into())),
                        ("language".into(), Vdf::Text(language.into())),
                    ]),
                ),
                (
                    "manifests".to_owned(),
                    Vdf::Map(vec![(
                        "public".into(),
                        Vdf::Map(vec![("size".into(), Vdf::Text(bytes.into()))]),
                    )]),
                ),
            ];
            if dlc {
                entries.push(("dlcappid".into(), Vdf::Text("1".into())));
            }
            Vdf::Map(entries)
        };
        let windows = Vdf::Map(vec![
            ("101".into(), depot("windows", "", "1000", false)),
            ("102".into(), depot("", "", "50", false)),
            ("103".into(), depot("windows", "french", "70", false)),
            ("104".into(), depot("windows", "", "900", true)),
            ("branches".into(), Vdf::map()),
        ]);
        assert_eq!(size(&windows), Some(1050));
        let native = Vdf::Map(vec![
            ("101".into(), depot("windows", "", "1000", false)),
            ("201".into(), depot("linux", "english", "800", false)),
        ]);
        assert_eq!(size(&native), Some(800));
        assert_eq!(size(&Vdf::map()), None);
    }

    #[test]
    fn refuses_another_file() {
        let dir = std::env::temp_dir().join(format!("games-appinfo-bad-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("appinfo.vdf");
        std::fs::write(&path, b"\"appinfo\" {}").unwrap();
        assert!(matches!(
            read(&path, &BTreeSet::from([1])),
            Err(Error::Format(_))
        ));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
