//! The system's time zone (lot I-07): `timedated` on the system bus sets it, polkit asking the
//! user when it must; the zones offered come from the time zone database's own list.

use std::path::Path;

use zbus::Connection;

use crate::Result;

pub const SERVICE: &str = "org.freedesktop.timedate1";
pub const PATH: &str = "/org/freedesktop/timedate1";
pub const INTERFACE: &str = "org.freedesktop.timedate1";
/// The list of the zones, and the link that names the current one.
pub const ZONES: &str = "/usr/share/zoneinfo/zone1970.tab";
pub const LOCALTIME: &str = "/etc/localtime";
/// Largest list read.
const MAX_LIST: u64 = 1 << 20;

/// Sets the time zone, such as `Europe/Paris`; polkit may ask for the user's password.
pub async fn set_zone(bus: &Connection, zone: &str) -> Result<()> {
    bus.call_method(
        Some(SERVICE),
        PATH,
        Some(INTERFACE),
        "SetTimezone",
        &(zone, true),
    )
    .await?;
    Ok(())
}

/// The zones of the list at `path` (`zone1970.tab`: country codes, coordinates, the zone),
/// sorted; `UTC` first.
pub fn zones(path: &Path) -> Vec<String> {
    let mut text = String::new();
    if let Ok(file) = std::fs::File::open(path) {
        use std::io::Read as _;
        let _ = file.take(MAX_LIST).read_to_string(&mut text);
    }
    let mut zones: Vec<String> = text
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split('\t').nth(2))
        .filter(|zone| valid(zone))
        .map(str::to_owned)
        .collect();
    zones.sort();
    zones.dedup();
    zones.insert(0, String::from("UTC"));
    zones
}

/// The zones of the list at `path` with the countries of each (ISO 3166 codes, the main one
/// first), sorted as `zones`; `UTC` first, of no country.
pub fn zones_with_countries(path: &Path) -> Vec<(String, Vec<String>)> {
    let mut text = String::new();
    if let Ok(file) = std::fs::File::open(path) {
        use std::io::Read as _;
        let _ = file.take(MAX_LIST).read_to_string(&mut text);
    }
    let mut zones: Vec<(String, Vec<String>)> = text
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let codes = fields.next()?;
            let zone = fields.nth(1)?;
            let codes = codes
                .split(',')
                .filter(|c| c.len() == 2 && c.chars().all(|c| c.is_ascii_uppercase()))
                .map(str::to_owned)
                .collect();
            valid(zone).then(|| (zone.to_owned(), codes))
        })
        .collect();
    zones.sort();
    zones.dedup_by(|a, b| a.0 == b.0);
    zones.insert(0, (String::from("UTC"), Vec::new()));
    zones
}

/// Where the zones' files are.
pub const ZONEINFO: &str = "/usr/share/zoneinfo";
/// Largest zone file read.
const MAX_ZONE_FILE: u64 = 1 << 16;

/// The offset from UTC of `zone`, in seconds east, at `unix` (seconds since 1970), from its
/// file under `dir` (`ZONEINFO`).
pub fn offset(dir: &Path, zone: &str, unix: i64) -> Option<i32> {
    if zone == "UTC" {
        return Some(0);
    }
    if !valid(zone) {
        return None;
    }
    let mut data = Vec::new();
    {
        use std::io::Read as _;
        let file = std::fs::File::open(dir.join(zone)).ok()?;
        file.take(MAX_ZONE_FILE).read_to_end(&mut data).ok()?;
    }
    tzif_offset(&data, unix)
}

/// The offset at `unix` of a TZif file (RFC 8536): its transitions, then the rule of its
/// footer past the last one.
pub fn tzif_offset(data: &[u8], unix: i64) -> Option<i32> {
    let counts = |at: usize| -> Option<[usize; 6]> {
        if data.get(at..at + 4)? != b"TZif" {
            return None;
        }
        let mut counts = [0; 6];
        for (i, count) in counts.iter_mut().enumerate() {
            let start = at + 20 + 4 * i;
            *count = u32::from_be_bytes(data.get(start..start + 4)?.try_into().ok()?) as usize;
        }
        Some(counts)
    };
    let [isut, isstd, leap, time, types, chars] = counts(0)?;
    let version = *data.get(4)?;
    // Version 1 has 32-bit times only; later versions repeat the data with 64-bit times.
    let (at, [isut, isstd, leap, time, types, chars], size) = if version >= b'2' {
        let v1 = 44 + time * 5 + types * 6 + chars + leap * 8 + isstd + isut;
        (v1, counts(v1)?, 8)
    } else {
        (0, [isut, isstd, leap, time, types, chars], 4)
    };
    let times = at + 44;
    let indices = times + time * size;
    let infos = indices + time;
    let info = |i: usize| -> Option<i32> {
        let start = infos + i * 6;
        Some(i32::from_be_bytes(
            data.get(start..start + 4)?.try_into().ok()?,
        ))
    };
    let transition = |i: usize| -> Option<i64> {
        let start = times + i * size;
        let bytes = data.get(start..start + size)?;
        Some(if size == 8 {
            i64::from_be_bytes(bytes.try_into().ok()?)
        } else {
            i64::from(i32::from_be_bytes(bytes.try_into().ok()?))
        })
    };
    let end = infos + types * 6 + chars + leap * (size + 4) + isstd + isut;
    let footer = if size == 8 { data.get(end..) } else { None };
    let footer = footer
        .and_then(|rest| std::str::from_utf8(rest).ok())
        .map(|rest| rest.trim_matches('\n'))
        .filter(|rule| !rule.is_empty());
    let last = time.checked_sub(1).and_then(transition);
    if let (Some(rule), true) = (footer, last.is_none_or(|last| unix >= last)) {
        return posix_offset(rule, unix);
    }
    let mut found = None;
    for i in 0..time {
        if transition(i)? > unix {
            break;
        }
        found = Some(i);
    }
    let kind = match found {
        Some(i) => usize::from(*data.get(indices + i)?),
        None => 0,
    };
    info(kind)
}

/// The offset at `unix` of a POSIX TZ rule, such as `CET-1CEST,M3.5.0,M10.5.0/3`.
pub fn posix_offset(rule: &str, unix: i64) -> Option<i32> {
    let mut rest = rule;
    let name = |rest: &mut &str| -> Option<()> {
        if let Some(quoted) = rest.strip_prefix('<') {
            let close = quoted.find('>')?;
            *rest = &quoted[close + 1..];
        } else {
            let len = rest
                .find(|c: char| !c.is_ascii_alphabetic())
                .unwrap_or(rest.len());
            (len >= 3).then_some(())?;
            *rest = &rest[len..];
        }
        Some(())
    };
    // `[+-]hh[:mm[:ss]]`, in seconds.
    let clock = |rest: &mut &str| -> Option<i64> {
        let negative = rest.starts_with('-');
        let text = rest.trim_start_matches(['+', '-']);
        let len = text
            .find(|c: char| !c.is_ascii_digit() && c != ':')
            .unwrap_or(text.len());
        let mut seconds = 0;
        for (i, part) in text[..len].split(':').enumerate().take(3) {
            seconds += part.parse::<i64>().ok()? * [3600, 60, 1][i];
        }
        *rest = &text[len..];
        Some(if negative { -seconds } else { seconds })
    };
    name(&mut rest)?;
    // POSIX counts west of Greenwich: the offset east is its opposite.
    let standard = -clock(&mut rest)?;
    if rest.is_empty() {
        return i32::try_from(standard).ok();
    }
    name(&mut rest)?;
    let summer = if rest.starts_with(',') || rest.is_empty() {
        standard + 3600
    } else {
        -clock(&mut rest)?
    };
    let mut rules = rest.strip_prefix(',')?.split(',');
    let (start, end) = (rules.next()?, rules.next()?);
    let year = civil_from_days((unix + standard).div_euclid(86_400)).0;
    // The day and time of a rule `Mm.w.d[/time]`, `Jn[/time]` or `n[/time]`, local.
    let when = |spec: &str, year: i64| -> Option<i64> {
        let (date, time) = match spec.split_once('/') {
            Some((date, time)) => (date, clock(&mut { time })?),
            None => (spec, 7200),
        };
        let day = if let Some(m) = date.strip_prefix('M') {
            let mut parts = m.split('.').map(str::parse::<i64>);
            let (month, week, weekday) = (
                parts.next()?.ok()?,
                parts.next()?.ok()?,
                parts.next()?.ok()?,
            );
            let first = days_from_civil(year, month, 1);
            // 1970-01-01 was a Thursday (4).
            let first_weekday = (first + 4).rem_euclid(7);
            let mut day = first + (weekday - first_weekday).rem_euclid(7) + (week - 1) * 7;
            let next_month = if month == 12 {
                days_from_civil(year + 1, 1, 1)
            } else {
                days_from_civil(year, month + 1, 1)
            };
            while day >= next_month {
                day -= 7;
            }
            day
        } else if let Some(n) = date.strip_prefix('J') {
            // 1 to 365, February 29 never counted.
            let n: i64 = n.parse().ok()?;
            let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
            days_from_civil(year, 1, 1) + n - 1 + i64::from(leap && n > 59)
        } else {
            days_from_civil(year, 1, 1) + date.parse::<i64>().ok()?
        };
        Some(day * 86_400 + time)
    };
    // The start is in standard time, the end in summer time.
    let begins = when(start, year)? - standard;
    let ends = when(end, year)? - summer;
    let in_summer = if begins < ends {
        (begins..ends).contains(&unix)
    } else {
        !(ends..begins).contains(&unix)
    };
    i32::try_from(if in_summer { summer } else { standard }).ok()
}

/// Days since 1970-01-01 of a date of the proleptic Gregorian calendar.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year - era * 400;
    let of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let of_cycle = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    era * 146_097 + of_cycle - 719_468
}

/// The year, month and day of a count of days since 1970-01-01.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let of_era = z - era * 146_097;
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * of_year + 2) / 153;
    let day = of_year - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// The current zone: where `/etc/localtime` points under `zoneinfo/`.
pub fn current(localtime: &Path) -> Option<String> {
    let target = std::fs::read_link(localtime).ok()?;
    let text = target.to_string_lossy();
    let zone = text.split("zoneinfo/").nth(1)?;
    valid(zone).then(|| zone.to_owned())
}

/// A zone name: `Area/Place`, letters, digits, `_`, `-`, `+`, `/`; never `..`.
pub fn valid(zone: &str) -> bool {
    !zone.is_empty()
        && zone.len() <= 64
        && !zone.contains("..")
        && !zone.starts_with('/')
        && zone
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '+' | '/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_zones_come_from_the_list_and_the_link() {
        let dir = std::env::temp_dir().join(format!("zones-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let list = dir.join("zone1970.tab");
        std::fs::write(
            &list,
            "# comment\nFR,MC\t+4852+00220\tEurope/Paris\nCA\t+4531-07334\tAmerica/Toronto\t\n\
             XX\t+0\t../etc/passwd\n",
        )
        .unwrap();
        assert_eq!(zones(&list), ["UTC", "America/Toronto", "Europe/Paris"]);
        let link = dir.join("localtime");
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink("../usr/share/zoneinfo/Europe/Paris", &link).unwrap();
        assert_eq!(current(&link).as_deref(), Some("Europe/Paris"));
        assert!(!valid("Europe/../x") && valid("Etc/GMT+1"));
        assert_eq!(
            zones_with_countries(&list),
            [
                (String::from("UTC"), vec![]),
                (String::from("America/Toronto"), vec![String::from("CA")]),
                (
                    String::from("Europe/Paris"),
                    vec![String::from("FR"), String::from("MC")]
                ),
            ]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The rules of the zones' footers: summer and winter on both sides of the equator, a
    /// zone without summer, a zone half an hour off, the day of the change.
    #[test]
    fn the_offset_follows_the_rule_of_the_zone() {
        // 2026-01-15 and 2026-07-15 at noon UTC.
        let (winter, summer) = (1_768_478_400, 1_784_116_800);
        let paris = "CET-1CEST,M3.5.0,M10.5.0/3";
        assert_eq!(posix_offset(paris, winter), Some(3600));
        assert_eq!(posix_offset(paris, summer), Some(7200));
        let sydney = "AEST-10AEDT,M10.1.0,M4.1.0/3";
        assert_eq!(posix_offset(sydney, winter), Some(11 * 3600));
        assert_eq!(posix_offset(sydney, summer), Some(10 * 3600));
        assert_eq!(posix_offset("<-03>3", summer), Some(-3 * 3600));
        assert_eq!(posix_offset("IST-5:30", winter), Some(5 * 3600 + 1800));
        let new_york = "EST5EDT,M3.2.0,M11.1.0";
        assert_eq!(posix_offset(new_york, winter), Some(-5 * 3600));
        assert_eq!(posix_offset(new_york, summer), Some(-4 * 3600));
        // 2026-03-29, the last Sunday of March: summer from 01:00 UTC.
        assert_eq!(posix_offset(paris, 1_774_745_999), Some(3600));
        assert_eq!(posix_offset(paris, 1_774_746_000), Some(7200));
        assert_eq!(civil_from_days(days_from_civil(2024, 2, 29)), (2024, 2, 29));
    }

    /// A real zone file, when the machine has one: the transitions, then the footer.
    #[test]
    fn the_offset_of_a_zone_file() {
        let dir = Path::new(ZONEINFO);
        if !dir.join("Europe/Paris").exists() {
            return;
        }
        assert_eq!(offset(dir, "Europe/Paris", 1_768_478_400), Some(3600));
        assert_eq!(offset(dir, "Europe/Paris", 1_784_116_800), Some(7200));
        // 1990, from the transitions.
        assert_eq!(offset(dir, "Europe/Paris", 646_747_200), Some(7200));
        assert_eq!(offset(dir, "Asia/Kolkata", 1_768_478_400), Some(19_800));
        assert_eq!(offset(dir, "UTC", 0), Some(0));
        assert_eq!(offset(dir, "../etc/passwd", 0), None);
    }
}
