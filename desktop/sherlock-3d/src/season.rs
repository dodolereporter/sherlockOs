//! Sherlock's outfits by the date (lot M-02): the seasonal variants of the model's repository.
//!
//! The repository `dodolereporter/sherlock` dresses Sherlock for the four seasons and for the
//! feasts of the year, one file per theme in `saisons/` (`sherlock-<theme>.glb`: the same
//! skeleton and clips, with its outfit). Its boards give the calendar below. A theme whose file
//! is not there yet (Christmas, Halloween…) falls back to the next one of `themes`, then to the
//! season, then to `sherlock.glb`.

use std::ffi::OsString;
use std::mem::MaybeUninit;

/// Environment variable that sets the date the outfit is chosen by (`2026-12-24`), instead of
/// today's: to look at another outfit, and for the captures.
pub const DATE_VARIABLE: &str = "SHERLOCKOS_MASCOT_DATE";

/// A day of the calendar, in the local time zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

impl Date {
    pub const fn new(year: i32, month: u8, day: u8) -> Self {
        Self { year, month, day }
    }

    /// `2026-12-01`; `None` for anything else, or a day the month does not have.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.trim().splitn(3, '-');
        let year = parts.next()?.parse().ok()?;
        let month = parts.next()?.parse().ok()?;
        let day = parts.next()?.parse().ok()?;
        let date = Self::new(year, month, day);
        (Self::from_days(date.days()) == date).then_some(date)
    }

    /// Days since 1970-01-01, in the proleptic Gregorian calendar.
    fn days(self) -> i64 {
        // Howard Hinnant's `days_from_civil`: the year starts in March, so that the leap day
        // ends it.
        let month = i64::from(self.month);
        let year = i64::from(self.year) - i64::from(month <= 2);
        let era = year.div_euclid(400);
        let of_era = year - era * 400;
        let of_year = (153 * ((month + 9) % 12) + 2) / 5 + i64::from(self.day) - 1;
        let of_cycle = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
        era * 146_097 + of_cycle - 719_468
    }

    /// The date `days` after 1970-01-01.
    fn from_days(days: i64) -> Self {
        let days = days + 719_468;
        let era = days.div_euclid(146_097);
        let of_cycle = days - era * 146_097;
        let of_era = (of_cycle - of_cycle / 1460 + of_cycle / 36_524 - of_cycle / 146_096) / 365;
        let of_year = of_cycle - (365 * of_era + of_era / 4 - of_era / 100);
        let shifted = (5 * of_year + 2) / 153;
        let day = of_year - (153 * shifted + 2) / 5 + 1;
        let month = if shifted < 10 {
            shifted + 3
        } else {
            shifted - 9
        };
        let year = of_era + era * 400 + i64::from(month <= 2);
        Self::new(
            i32::try_from(year).unwrap_or(i32::MAX),
            u8::try_from(month).unwrap_or(1),
            u8::try_from(day).unwrap_or(1),
        )
    }
}

/// Easter Sunday of `year` (Gregorian computus: Meeus, Jones and Butcher).
pub fn easter(year: i32) -> Date {
    let a = year % 19;
    let (b, c) = (year / 100, year % 100);
    let (d, e) = (b / 4, b % 4);
    let f = (b + 8) / 25;
    let g = (b - f + 1) / 3;
    let h = (19 * a + b - d - g + 15) % 30;
    let (i, k) = (c / 4, c % 4);
    let l = (32 + 2 * e + 2 * i - h - k) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    let month = (h + l - 7 * m + 114) / 31;
    let day = (h + l - 7 * m + 114) % 31 + 1;
    Date::new(
        year,
        u8::try_from(month).unwrap_or(4),
        u8::try_from(day).unwrap_or(1),
    )
}

/// An outfit of the model's repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Spring,
    Summer,
    Autumn,
    Winter,
    NewYear,
    Epiphany,
    Candlemas,
    Valentine,
    MardiGras,
    Easter,
    MayDay,
    MusicDay,
    BastilleDay,
    Halloween,
    Christmas,
}

impl Theme {
    pub const ALL: [Self; 15] = [
        Self::Spring,
        Self::Summer,
        Self::Autumn,
        Self::Winter,
        Self::NewYear,
        Self::Epiphany,
        Self::Candlemas,
        Self::Valentine,
        Self::MardiGras,
        Self::Easter,
        Self::MayDay,
        Self::MusicDay,
        Self::BastilleDay,
        Self::Halloween,
        Self::Christmas,
    ];

    /// Its name in the model's repository, `sherlock-<name>.glb`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Spring => "printemps",
            Self::Summer => "ete",
            Self::Autumn => "automne",
            Self::Winter => "hiver",
            Self::NewYear => "nouvel_an",
            Self::Epiphany => "epiphanie",
            Self::Candlemas => "chandeleur",
            Self::Valentine => "saint_valentin",
            Self::MardiGras => "mardi_gras",
            Self::Easter => "paques",
            Self::MayDay => "premier_mai",
            Self::MusicDay => "musique",
            Self::BastilleDay => "quatorze_juillet",
            Self::Halloween => "halloween",
            Self::Christmas => "noel",
        }
    }

    /// Its file, in the folder of the seasonal models.
    pub fn file_name(self) -> String {
        format!("sherlock-{}.glb", self.name())
    }
}

/// The season of `date`, by the dates of the model's board.
pub fn season(date: Date) -> Theme {
    match (date.month, date.day) {
        (3, 20..) | (4 | 5, _) | (6, ..=20) => Theme::Spring,
        (6, _) | (7 | 8, _) | (9, ..=22) => Theme::Summer,
        (9, _) | (10 | 11, _) | (12, ..=20) => Theme::Autumn,
        _ => Theme::Winter,
    }
}

/// The feast of `date`, if there is one, by the dates of the model's boards.
pub fn feast(date: Date) -> Option<Theme> {
    let theme = match (date.month, date.day) {
        (12, 31) | (1, 1..=2) => Theme::NewYear,
        // « 1re quinzaine de janvier », after the New Year.
        (1, 3..=15) => Theme::Epiphany,
        (2, 2) => Theme::Candlemas,
        (2, 14) => Theme::Valentine,
        (5, 1) => Theme::MayDay,
        (6, 21) => Theme::MusicDay,
        (7, 13..=14) => Theme::BastilleDay,
        // « Dernière semaine d'octobre ».
        (10, 25..=31) => Theme::Halloween,
        (12, _) => Theme::Christmas,
        _ => {
            let day = date.days();
            let easter = easter(date.year).days();
            // Shrove Tuesday, 47 days before Easter: its week, Monday to Sunday.
            let shrove = easter - 47;
            if (easter - 1..=easter + 1).contains(&day) {
                // The Easter weekend, with its Monday.
                Theme::Easter
            } else if (shrove - 1..=shrove + 5).contains(&day) {
                Theme::MardiGras
            } else {
                return None;
            }
        }
    };
    Some(theme)
}

/// The outfits for `date`, the first one wanted first: the feast, then the season. Christmas,
/// all of December, falls back to the winter outfit, scarf on, as the model's advent calendar
/// does, rather than to the autumn one.
pub fn themes(date: Date) -> Vec<Theme> {
    let mut themes = Vec::with_capacity(3);
    if let Some(feast) = feast(date) {
        themes.push(feast);
        if feast == Theme::Christmas {
            themes.push(Theme::Winter);
        }
    }
    let season = season(date);
    if !themes.contains(&season) {
        themes.push(season);
    }
    themes
}

/// Today, in the local time zone; or the date of `SHERLOCKOS_MASCOT_DATE`.
pub fn today() -> Option<Date> {
    today_from(&|name| std::env::var_os(name))
}

/// `today`, reading the environment through `var`.
pub fn today_from(var: &dyn Fn(&str) -> Option<OsString>) -> Option<Date> {
    if let Some(text) = var(DATE_VARIABLE).filter(|v| !v.is_empty()) {
        let date = text.to_str().and_then(Date::parse);
        if date.is_none() {
            tracing::warn!("{DATE_VARIABLE}: not a date (YYYY-MM-DD): {text:?}");
        }
        return date;
    }
    local_today()
}

fn local_today() -> Option<Date> {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    let seconds = libc::time_t::try_from(seconds).ok()?;
    let mut tm = MaybeUninit::<libc::tm>::uninit();
    // SAFETY: `localtime_r` is the reentrant version of `localtime`: it reads `seconds` through
    // a pointer to a local variable and only writes into the structure passed to it, valid for
    // the whole call. It returns a null pointer on failure; otherwise the structure is filled
    // in and can be read.
    let tm = unsafe {
        if libc::localtime_r(&seconds, tm.as_mut_ptr()).is_null() {
            return None;
        }
        tm.assume_init()
    };
    Some(Date::new(
        tm.tm_year.checked_add(1900)?,
        u8::try_from(tm.tm_mon + 1).ok()?,
        u8::try_from(tm.tm_mday).ok()?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on(year: i32, month: u8, day: u8) -> Vec<Theme> {
        themes(Date::new(year, month, day))
    }

    #[test]
    fn dates_parse_and_count_days() {
        assert_eq!(Date::parse("2026-12-01"), Some(Date::new(2026, 12, 1)));
        assert_eq!(Date::parse(" 2028-02-29\n"), Some(Date::new(2028, 2, 29)));
        for wrong in [
            "2027-02-29",
            "2026-13-01",
            "2026-12",
            "tomorrow",
            "2026-12-00",
        ] {
            assert_eq!(Date::parse(wrong), None, "{wrong}");
        }
        assert_eq!(Date::new(1970, 1, 1).days(), 0);
        assert_eq!(Date::new(2026, 12, 1).days(), 20_788);
        let next = |date: Date, days: i64| Date::from_days(date.days() + days);
        assert_eq!(next(Date::new(2026, 12, 31), 1), Date::new(2027, 1, 1));
        assert_eq!(next(Date::new(2028, 3, 1), -1), Date::new(2028, 2, 29));
    }

    #[test]
    fn easter_falls_on_its_sunday() {
        assert_eq!(easter(2025), Date::new(2025, 4, 20));
        assert_eq!(easter(2026), Date::new(2026, 4, 5));
        assert_eq!(easter(2027), Date::new(2027, 3, 28));
        assert_eq!(easter(2038), Date::new(2038, 4, 25));
        assert_eq!(easter(2285), Date::new(2285, 3, 22));
    }

    #[test]
    fn december_is_christmas_then_winter() {
        // The first of December: Christmas, whose file is not there yet, then the winter outfit.
        assert_eq!(
            on(2026, 12, 1),
            [Theme::Christmas, Theme::Winter, Theme::Autumn]
        );
        assert_eq!(on(2026, 12, 24), [Theme::Christmas, Theme::Winter]);
        assert_eq!(on(2026, 12, 31), [Theme::NewYear, Theme::Winter]);
        assert_eq!(on(2027, 1, 2), [Theme::NewYear, Theme::Winter]);
        assert_eq!(on(2027, 1, 6), [Theme::Epiphany, Theme::Winter]);
        assert_eq!(on(2027, 1, 16), [Theme::Winter]);
    }

    #[test]
    fn the_seasons_turn_on_the_boards_dates() {
        for (month, day, wanted) in [
            (3, 19, Theme::Winter),
            (3, 20, Theme::Spring),
            (6, 20, Theme::Spring),
            (6, 22, Theme::Summer),
            (9, 22, Theme::Summer),
            (9, 23, Theme::Autumn),
            (11, 30, Theme::Autumn),
            (12, 21, Theme::Winter),
        ] {
            assert_eq!(season(Date::new(2027, month, day)), wanted, "{month}-{day}");
        }
        assert_eq!(on(2027, 6, 21), [Theme::MusicDay, Theme::Summer]);
        assert_eq!(on(2027, 8, 15), [Theme::Summer]);
    }

    #[test]
    fn the_feasts_of_the_year() {
        assert_eq!(feast(Date::new(2027, 2, 2)), Some(Theme::Candlemas));
        assert_eq!(feast(Date::new(2027, 2, 14)), Some(Theme::Valentine));
        assert_eq!(feast(Date::new(2027, 5, 1)), Some(Theme::MayDay));
        assert_eq!(feast(Date::new(2027, 7, 13)), Some(Theme::BastilleDay));
        assert_eq!(feast(Date::new(2027, 10, 24)), None);
        assert_eq!(feast(Date::new(2027, 10, 31)), Some(Theme::Halloween));
        assert_eq!(feast(Date::new(2027, 11, 1)), None);
        // 2027: Easter on 28 March, Shrove Tuesday on 9 February.
        for (month, day, theme) in [
            (3, 26, None),
            (3, 27, Some(Theme::Easter)),
            (3, 29, Some(Theme::Easter)),
            (3, 30, None),
            (2, 7, None),
            (2, 8, Some(Theme::MardiGras)),
            (2, 14, Some(Theme::Valentine)),
            (2, 15, None),
        ] {
            assert_eq!(feast(Date::new(2027, month, day)), theme, "{month}-{day}");
        }
        assert_eq!(on(2027, 3, 27), [Theme::Easter, Theme::Spring]);
    }

    #[test]
    fn the_date_can_be_set() {
        let set = |value: &'static str| {
            move |name: &str| (name == DATE_VARIABLE).then(|| OsString::from(value))
        };
        assert_eq!(today_from(&set("2027-04-01")), Some(Date::new(2027, 4, 1)));
        assert_eq!(today_from(&set("soon")), None);
        let today = today_from(&|_| None).expect("the local date");
        assert!(today.year >= 2026, "{today:?}");
    }

    #[test]
    fn every_theme_has_its_own_file() {
        let mut names: Vec<_> = Theme::ALL.iter().map(|t| t.file_name()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), Theme::ALL.len());
        assert_eq!(Theme::Winter.file_name(), "sherlock-hiver.glb");
    }
}
