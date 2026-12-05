//! The interface's languages and regional formats (ADR 0047, lot I-01).
//!
//! Every interface text is a Project Fluent message, in
//! `desktop/sherlock-ui/locales/<lang>/<domain>.ftl`, compiled into the library. A program asks
//! for a message by its key: `t!("common-items", count = 3)`, or through a `Tr` constant where a
//! `&'static str` is needed (a menu's label). A program calls `init` at start: the language is
//! then the session's (`LANGUAGE`, `LC_ALL`, `LC_MESSAGES`, `LANG`), French when none is
//! supported. Without `init` (the tests), French and its formats: the same on every machine. A
//! message missing in a language falls back to French, then to its key.
//!
//! Regional formats are apart from the language: `Region` reads `LC_TIME` and `LC_NUMERIC`
//! (then `LC_ALL`, `LANG`) for the clock, the separators and the first day of the week.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock};

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};

pub use fluent_bundle::FluentValue as Value;

/// The languages of the interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Language {
    French,
    English,
}

impl Language {
    pub const ALL: [Self; 2] = [Self::French, Self::English];

    /// The language everything falls back to: the author's, and the reference of the texts.
    pub const FALLBACK: Self = Self::French;

    /// Its code, as the folders of `locales` are named.
    pub fn code(self) -> &'static str {
        match self {
            Self::French => "fr",
            Self::English => "en",
        }
    }

    /// The language of a locale such as `en_GB.UTF-8` or `fr`, if supported.
    pub fn from_locale(locale: &str) -> Option<Self> {
        let code = locale.split(['_', '.', '@', '-']).next()?.to_lowercase();
        Self::ALL.into_iter().find(|l| l.code() == code)
    }

    /// The session's language: the first supported among `LANGUAGE` (a list separated by
    /// colons), then `LC_ALL`, `LC_MESSAGES`, `LANG`; the fallback when none is.
    pub fn from_env() -> Self {
        Self::from_vars(|name| std::env::var(name).ok())
    }

    /// `from_env` with the variables given: for the tests.
    pub fn from_vars(var: impl Fn(&str) -> Option<String>) -> Self {
        let listed = var("LANGUAGE").unwrap_or_default();
        let candidates = listed.split(':').map(String::from).chain(
            ["LC_ALL", "LC_MESSAGES", "LANG"]
                .into_iter()
                .filter_map(&var),
        );
        candidates
            .filter(|l| !l.is_empty() && l != "C" && l != "POSIX")
            .find_map(|l| Self::from_locale(&l))
            .unwrap_or(Self::FALLBACK)
    }

    fn index(self) -> usize {
        match self {
            Self::French => 0,
            Self::English => 1,
        }
    }
}

/// The files of a domain, in every language: `locales/<lang>/<domain>.ftl`.
macro_rules! domains {
    ($($domain:literal),* $(,)?) => {
        &[$(
            (Language::French, $domain, include_str!(concat!("../locales/fr/", $domain, ".ftl"))),
            (Language::English, $domain, include_str!(concat!("../locales/en/", $domain, ".ftl"))),
        )*]
    };
}

/// The translations, by language and domain, compiled in. A program's lot adds its domain, one
/// per line.
#[rustfmt::skip]
pub const SOURCES: &[(Language, &str, &str)] = domains![
    "common",
    "control-room",
    "evidence",
    "places",
    "bar",
    "compositor",
    "dock",
    "lock",
    "greeter",
    "consent",
    "panel",
    "launcher",
    "apps",
    "notifications",
    "clipboard",
    "screen-share",
    "sherlock",
    "wallpapers",
    "presence",
    "installer",
    "sherlock-app",
    "sherlock-steps",
    "modules",
    "terminal",
    "games",
    "games-compat",
];

/// The language chosen, 0 until read from the session.
static CHOSEN: AtomicU8 = AtomicU8::new(0);

thread_local! {
    /// A language for this thread only: a test draws in English while the others run in French.
    static THREAD: std::cell::Cell<Option<Language>> = const { std::cell::Cell::new(None) };
}

/// The language of the interface: the session's once `init` ran, French until then; this
/// thread's when one is set (`set_thread_language`).
pub fn language() -> Language {
    if let Some(language) = THREAD.with(std::cell::Cell::get) {
        return language;
    }
    match CHOSEN.load(Ordering::Relaxed) {
        2 => Language::English,
        _ => Language::French,
    }
}

/// Chooses the language for this thread only, or forgets it: for the tests.
pub fn set_thread_language(language: Option<Language>) {
    THREAD.with(|cell| cell.set(language));
}

/// Takes the language and the regional formats of the session: a program calls it at start.
pub fn init() {
    set_language(Language::from_env());
    set_region(Region::from_env());
}

/// The regional formats chosen; French until `init` or `set_region`.
static REGION: Mutex<Region> = Mutex::new(Region::FRENCH);

/// Chooses the regional formats, for this process.
pub fn set_region(region: Region) {
    if let Ok(mut current) = REGION.lock() {
        *current = region;
    }
}

/// Chooses the language of the interface, for this process.
pub fn set_language(language: Language) {
    let value = match language {
        Language::French => 1,
        Language::English => 2,
    };
    CHOSEN.store(value, Ordering::Relaxed);
}

type Bundle = FluentBundle<FluentResource>;

/// The bundle of a language, built on first use.
fn bundle(language: Language) -> &'static Bundle {
    static BUNDLES: [OnceLock<Bundle>; 2] = [OnceLock::new(), OnceLock::new()];
    BUNDLES[language.index()].get_or_init(|| {
        let id = language
            .code()
            .parse()
            .unwrap_or_else(|_| unic_langid::LanguageIdentifier::default());
        let mut bundle = FluentBundle::new_concurrent(vec![id]);
        // No Unicode isolation marks around the variables: the interface is left to right, and
        // the marks would show in the tests and the logs.
        bundle.set_use_isolating(false);
        for (_, _, text) in SOURCES.iter().filter(|(l, _, _)| *l == language) {
            let resource = match FluentResource::try_new((*text).to_owned()) {
                Ok(resource) => resource,
                Err((resource, _)) => resource,
            };
            // A key twice is a mistake the test finds; the first one stays.
            let _ = bundle.add_resource(resource);
        }
        bundle
    })
}

/// The message `key` in `language`, with `args`, if the language has it.
fn format(language: Language, key: &str, args: Option<&FluentArgs<'_>>) -> Option<String> {
    let bundle = bundle(language);
    let pattern = bundle.get_message(key)?.value()?;
    let mut errors = Vec::new();
    Some(
        bundle
            .format_pattern(pattern, args, &mut errors)
            .into_owned(),
    )
}

/// The message `key` in the interface's language, with `args`: French when the language lacks
/// it, the key itself when French lacks it too.
pub fn translate(key: &str, args: &[(&str, FluentValue<'_>)]) -> String {
    translate_in(language(), key, args)
}

/// The message `key` in `language`, whatever the interface's: French when the language lacks
/// it, the key itself when French lacks it too.
pub fn translate_in(language: Language, key: &str, args: &[(&str, FluentValue<'_>)]) -> String {
    let mut fluent = FluentArgs::new();
    for (name, value) in args {
        fluent.set(*name, value.clone());
    }
    let args = (!args.is_empty()).then_some(&fluent);
    format(language, key, args)
        .or_else(|| format(Language::FALLBACK, key, args))
        .unwrap_or_else(|| key.to_owned())
}

/// The name of a country by its ISO 3166 code, in the interface's language (lot I-07): the
/// code itself when the files lack it.
pub fn country_name(code: &str) -> String {
    let key = format!("{PLACE_COUNTRY}{code}");
    let name = translate(&key, &[]);
    if name == key { code.to_owned() } else { name }
}

/// The city of a time zone, such as `Europe/London`, in the interface's language: the zone's
/// own name of the place, its `_` as spaces, when the files have none.
pub fn city_name(zone: &str) -> String {
    let key = format!("{PLACE_CITY}{}", zone.replace('/', "-"));
    let name = translate(&key, &[]);
    if name != key {
        return name;
    }
    zone.rsplit('/').next().unwrap_or(zone).replace('_', " ")
}

/// The keys of the places, which the code builds from a code or a zone rather than names.
pub const PLACE_COUNTRY: &str = "country-";
pub const PLACE_CITY: &str = "city-";

/// A message by its key, with its variables: `t!("common-items", count = n)`.
#[macro_export]
macro_rules! t {
    ($key:literal) => {
        $crate::i18n::translate($key, &[])
    };
    ($key:literal, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::i18n::translate(
            $key,
            &[$((stringify!($name), $crate::i18n::Value::from($value))),+],
        )
    };
}

/// A message without variables, as a constant: `pub const OPEN: Tr = Tr("evidence-open");`.
/// `get` gives the text in the interface's language, kept for the life of the process.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Tr(pub &'static str);

impl Tr {
    pub fn key(self) -> &'static str {
        self.0
    }

    /// The text, once per key and language: a `&'static str` for the labels that need one.
    pub fn get(self) -> &'static str {
        static KEPT: Mutex<Option<HashMap<(Language, &'static str), &'static str>>> =
            Mutex::new(None);
        let language = language();
        let Ok(mut kept) = KEPT.lock() else {
            return self.0;
        };
        let kept = kept.get_or_insert_with(HashMap::new);
        if let Some(text) = kept.get(&(language, self.0)) {
            return text;
        }
        // Bounded: one text per key and language, kept as long as the program.
        let text: &'static str = Box::leak(translate(self.0, &[]).into_boxed_str());
        kept.insert((language, self.0), text);
        text
    }

    /// The text in `language`, whatever the interface's: a name looked for in every language
    /// (a folder made in another session, lot I-04). French when `language` lacks it.
    pub fn in_language(self, language: Language) -> String {
        format(language, self.0, None)
            .or_else(|| format(Language::FALLBACK, self.0, None))
            .unwrap_or_else(|| self.0.to_owned())
    }
}

impl std::fmt::Display for Tr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.get())
    }
}

#[cfg(feature = "iced")]
impl<'a> iced::advanced::text::IntoFragment<'a> for Tr {
    fn into_fragment(self) -> iced::advanced::text::Fragment<'a> {
        std::borrow::Cow::Borrowed(self.get())
    }
}

impl AsRef<str> for Tr {
    fn as_ref(&self) -> &str {
        self.get()
    }
}

impl AsRef<std::path::Path> for Tr {
    fn as_ref(&self) -> &std::path::Path {
        std::path::Path::new(self.get())
    }
}

impl PartialEq<Tr> for String {
    fn eq(&self, other: &Tr) -> bool {
        self == other.get()
    }
}

impl PartialEq<Tr> for &str {
    fn eq(&self, other: &Tr) -> bool {
        *self == other.get()
    }
}

impl PartialEq<Tr> for str {
    fn eq(&self, other: &Tr) -> bool {
        self == other.get()
    }
}

impl From<Tr> for &'static str {
    fn from(tr: Tr) -> Self {
        tr.get()
    }
}

impl From<Tr> for std::borrow::Cow<'static, str> {
    fn from(tr: Tr) -> Self {
        std::borrow::Cow::Borrowed(tr.get())
    }
}

impl From<Tr> for String {
    fn from(tr: Tr) -> Self {
        tr.get().to_owned()
    }
}

/// The checks of the translations (`tests/i18n.rs`, `just i18n-missing`): the keys of the files, and
/// those the code names.
pub mod check {
    use std::collections::BTreeSet;
    use std::path::Path;

    use super::{Language, SOURCES};

    /// The keys the Rust files under `root` name: `t!("key"` and `Tr("key")`.
    pub fn used_keys(root: &Path) -> BTreeSet<String> {
        let mut keys = BTreeSet::new();
        let mut pending = vec![root.to_path_buf()];
        while let Some(dir) = pending.pop() {
            let Ok(items) = std::fs::read_dir(&dir) else {
                continue;
            };
            for item in items.flatten() {
                let path = item.path();
                let name = item.file_name().to_string_lossy().into_owned();
                if path.is_dir() && name != "target" && !name.starts_with('.') {
                    pending.push(path);
                } else if name.ends_with(".rs")
                    && let Ok(text) = std::fs::read_to_string(&path)
                {
                    keys.extend(keys_in(&text));
                }
            }
        }
        keys
    }

    /// The keys named in a Rust text, comments left out.
    pub fn keys_in(text: &str) -> Vec<String> {
        let mut found = Vec::new();
        let code: Vec<&str> = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect();
        let text = code.join("\n");
        for opening in ["t!(", "Tr("] {
            for (at, _) in text.match_indices(opening) {
                let Some(rest) = text[at + opening.len()..].trim_start().strip_prefix('"') else {
                    continue;
                };
                if let Some(end) = rest.find('"') {
                    let key = &rest[..end];
                    if is_key(key) {
                        found.push(key.to_owned());
                    }
                }
            }
        }
        found
    }

    /// A message's key: lower case, digits and dashes, a dash inside.
    pub fn is_key(text: &str) -> bool {
        text.contains('-')
            && text
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    }

    /// The keys of each language missing from it, compared with every other language and with
    /// the keys the code names.
    pub fn missing(used: &BTreeSet<String>) -> Vec<(Language, Vec<String>)> {
        let all: BTreeSet<String> = Language::ALL
            .into_iter()
            .flat_map(super::keys)
            .chain(used.iter().cloned())
            .collect();
        Language::ALL
            .into_iter()
            .map(|language| {
                let has: BTreeSet<String> = super::keys(language).into_iter().collect();
                (language, all.difference(&has).cloned().collect())
            })
            .collect()
    }

    /// The keys of the files that no code names.
    pub fn unused(used: &BTreeSet<String>) -> Vec<String> {
        let all: BTreeSet<String> = Language::ALL.into_iter().flat_map(super::keys).collect();
        all.difference(used)
            .filter(|key| {
                !key.starts_with(super::PLACE_COUNTRY) && !key.starts_with(super::PLACE_CITY)
            })
            .cloned()
            .collect()
    }

    /// The errors of each file, as Fluent reads it.
    pub fn errors() -> Vec<String> {
        SOURCES
            .iter()
            .filter_map(|(language, domain, text)| {
                let errors = match fluent_bundle::FluentResource::try_new((*text).to_owned()) {
                    Ok(_) => return None,
                    Err((_, errors)) => errors,
                };
                Some(format!("{}/{domain}.ftl: {errors:?}", language.code()))
            })
            .collect()
    }
}

/// The keys of a language, from its files.
pub fn keys(language: Language) -> Vec<String> {
    SOURCES
        .iter()
        .filter(|(l, _, _)| *l == language)
        .flat_map(|(_, _, text)| message_keys(text))
        .collect()
}

/// The keys of the messages of a Fluent file: its lines that start with a key and `=`.
pub fn message_keys(text: &str) -> Vec<String> {
    text.lines()
        .filter(|line| line.starts_with(|c: char| c.is_ascii_lowercase()))
        .filter_map(|line| line.split_once('=').map(|(key, _)| key.trim().to_owned()))
        .collect()
}

/// The region's conventions for dates, hours and numbers, apart from the language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    /// The 12-hour clock with « AM » and « PM ».
    pub twelve_hours: bool,
    pub decimal: char,
    /// Between thousands; none under ten thousand, as French and English typography do.
    pub thousands: char,
    /// The first day of the week: 0 for Sunday, 1 for Monday.
    pub first_weekday: u8,
}

impl Region {
    /// French conventions: the reference.
    pub const FRENCH: Self = Self {
        twelve_hours: false,
        decimal: ',',
        thousands: '\u{202F}',
        first_weekday: 1,
    };

    /// The conventions of a locale such as `en_US.UTF-8`: by its territory, else its language.
    pub fn from_locale(locale: &str) -> Self {
        let mut parts = locale
            .split(['.', '@'])
            .next()
            .unwrap_or_default()
            .split('_');
        let language = parts.next().unwrap_or_default().to_lowercase();
        let territory = parts.next().unwrap_or_default().to_uppercase();
        let english = Self {
            twelve_hours: false,
            decimal: '.',
            thousands: ',',
            first_weekday: 1,
        };
        match (language.as_str(), territory.as_str()) {
            ("en", "US" | "CA" | "AU" | "NZ" | "PH") => Self {
                twelve_hours: true,
                first_weekday: if territory == "AU" || territory == "NZ" {
                    1
                } else {
                    0
                },
                ..english
            },
            ("fr", "CA") => Self {
                first_weekday: 0,
                thousands: '\u{00A0}',
                ..Self::FRENCH
            },
            ("fr", "CH") => Self {
                decimal: '.',
                thousands: '\u{2019}',
                ..Self::FRENCH
            },
            ("de" | "es" | "it" | "pt", _) => Self {
                thousands: '.',
                ..Self::FRENCH
            },
            ("en", _) => english,
            _ => Self::FRENCH,
        }
    }

    /// The session's: `LC_TIME` for the clock and the week, `LC_NUMERIC` for numbers, then
    /// `LC_ALL` and `LANG`.
    pub fn from_env() -> Self {
        Self::from_vars(|name| std::env::var(name).ok())
    }

    pub fn from_vars(var: impl Fn(&str) -> Option<String>) -> Self {
        let pick = |specific: &str| {
            ["LC_ALL", specific, "LANG"]
                .into_iter()
                .filter_map(&var)
                .find(|v| !v.is_empty() && v != "C" && v != "POSIX")
                .unwrap_or_default()
        };
        let time = Self::from_locale(&pick("LC_TIME"));
        let numeric = Self::from_locale(&pick("LC_NUMERIC"));
        Self {
            decimal: numeric.decimal,
            thousands: numeric.thousands,
            ..time
        }
    }

    /// The regional formats of the interface: the session's once `init` ran.
    pub fn current() -> Self {
        REGION.lock().map_or(Self::FRENCH, |r| *r)
    }

    /// A time of day: « 18:02 », or « 6:02 PM ».
    pub fn clock(self, hour: u8, minute: u8) -> String {
        self.time_of_day(hour, minute, None)
    }

    /// A time of day to the second, as the bar shows it when asked (lot D-26s): « 18:02:07 »,
    /// or « 6:02:07 PM ».
    pub fn clock_seconds(self, hour: u8, minute: u8, second: u8) -> String {
        self.time_of_day(hour, minute, Some(second))
    }

    fn time_of_day(self, hour: u8, minute: u8, second: Option<u8>) -> String {
        let seconds = second.map(|s| format!(":{s:02}")).unwrap_or_default();
        if !self.twelve_hours {
            return format!("{hour:02}:{minute:02}{seconds}");
        }
        let (shown, morning) = match hour {
            0 => (12, true),
            1..=11 => (hour, true),
            12 => (12, false),
            _ => (hour - 12, false),
        };
        let time = format!("{shown}:{minute:02}{seconds}");
        if morning {
            crate::t!("common-clock-am", time = time)
        } else {
            crate::t!("common-clock-pm", time = time)
        }
    }

    /// A number with `decimals` digits after the separator, grouped by thousands from ten
    /// thousand.
    pub fn number(self, value: f64, decimals: usize) -> String {
        let text = format!("{:.*}", decimals, value.abs());
        let (whole, fraction) = text.split_once('.').unwrap_or((text.as_str(), ""));
        let mut grouped = String::new();
        let digits: Vec<char> = whole.chars().collect();
        for (i, digit) in digits.iter().enumerate() {
            let left = digits.len() - i;
            if i > 0 && left.is_multiple_of(3) && digits.len() > 4 {
                grouped.push(self.thousands);
            }
            grouped.push(*digit);
        }
        let sign = if value < 0.0 { "-" } else { "" };
        if fraction.is_empty() {
            format!("{sign}{grouped}")
        } else {
            format!("{sign}{grouped}{}{fraction}", self.decimal)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars<'a>(set: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            set.iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| (*v).to_owned())
        }
    }

    #[test]
    fn the_language_comes_from_the_session_and_falls_back_to_french() {
        let from = |set: &[(&str, &str)]| Language::from_vars(vars(set));
        assert_eq!(from(&[("LANG", "en_GB.UTF-8")]), Language::English);
        assert_eq!(from(&[("LANG", "de_DE.UTF-8")]), Language::French);
        assert_eq!(from(&[]), Language::French);
        assert_eq!(
            from(&[("LANGUAGE", "de:en"), ("LANG", "fr_FR.UTF-8")]),
            Language::English
        );
        assert_eq!(
            from(&[("LC_ALL", "C"), ("LC_MESSAGES", "en_US.UTF-8")]),
            Language::English
        );
    }

    #[test]
    fn the_region_is_apart_from_the_language() {
        let region = |set: &[(&str, &str)]| Region::from_vars(vars(set));
        let us = region(&[("LANG", "en_US.UTF-8")]);
        assert_eq!(us.clock(18, 2), "6:02 PM");
        assert_eq!(us.clock(0, 5), "12:05 AM");
        assert_eq!(us.first_weekday, 0);
        assert_eq!(us.number(1234.5, 1), "1234.5");
        assert_eq!(us.number(1_234_567.0, 0), "1,234,567");
        // English words with French formats.
        let mixed = region(&[("LANG", "en_GB.UTF-8"), ("LC_TIME", "fr_FR.UTF-8")]);
        assert_eq!(mixed.clock(18, 2), "18:02");
        // The bar's clock to the second (lot D-26s).
        assert_eq!(mixed.clock_seconds(18, 2, 7), "18:02:07");
        assert_eq!(us.clock_seconds(0, 5, 59), "12:05:59 AM");
        assert_eq!(mixed.decimal, '.');
        let french = region(&[("LANG", "fr_FR.UTF-8")]);
        assert_eq!(french.number(1.5, 1), "1,5");
        assert_eq!(french.number(-25_000.0, 0), "-25\u{202F}000");
        assert_eq!(french.first_weekday, 1);
    }
}
