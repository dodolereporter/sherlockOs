# ADR 0047: The interface in French and English, with Fluent, and regional formats apart

- Status: proposed
- Date: 2026-11-28
- Lot: I-01

## Context

ADR 0017 made development English and kept the interface « in French, addressing the user as
"tu" ». On 28 November 2026 the author asked for SherlockOS in French **and** English, ready for
other languages, with keyboards, time zones and regional formats.

Every interface text already lives in `desktop/sherlock-ui` (a rule of `CLAUDE.md`): the
programs take constants and small functions from `sherlock_ui::texts` and its siblings, and the
French grammar (plurals, « 1 élément » / « 6 éléments », elisions) is written by hand in those
functions. Dates, sizes and numbers are formatted in French there too, whatever the region.

What must be decided:

- the translation library and the format of the translations;
- where the translation files live, and how a program finds the language;
- what replaces the hand-written grammar (plurals, agreements);
- how the informal « tu » carries over to English;
- how regional formats (dates, 12 or 24 hours, numbers, first day of the week) are chosen,
  apart from the language;
- what this changes in ADR 0017.

## Options for the library

**gettext** (`gettext-rs`, or a pure-Rust reader of `.mo` files): the classic of the Linux
desktop, known to translators, with tools (Poedit, Weblate). But the source text is the key, so
French becomes a translation of an English source or the reverse; plurals are a formula per
language in the header, with no grammatical case, gender or selector; `gettext-rs` binds the C
library, and a pure-Rust reader means writing the `.po` toolchain ourselves.

**Project Fluent** (`fluent-bundle`, Mozilla, used by Firefox and several Rust programs):
messages identified by a key, so no language is the source; each language writes its own
grammar in the message (plural categories from Unicode CLDR, selectors on any variable, terms
shared between messages, attributes), without the program knowing about it; a pure-Rust
library; `.ftl` files are plain text, read by Weblate and Pontoon too. Its cost: a few crates
(`fluent-bundle`, `fluent-syntax`, `unic-langid`, `intl_pluralrules`, `intl-memoizer`), and a
format less known to translators than `.po`.

## Decision

1. **Fluent.** The interface texts are Fluent messages, read by `fluent-bundle` (pinned, pure
   Rust). A message is named by a key in English kebab-case, prefixed by its program:
   `evidence-empty-folder`, `common-items`.

2. **One folder, in `sherlock-ui`.** The files are `desktop/sherlock-ui/locales/<lang>/<domain>.ftl`
   (`fr/evidence.ftl`, `en/evidence.ftl`, `fr/common.ftl`…), compiled into the library
   (`include_str!`): no file to install, no file missing at run time. `sherlock-ui` stays the
   only place for interface text; the programs keep asking it by key.

3. **The language comes from the session's locale.** The first language supported among
   `LANGUAGE` (a list), then `LC_ALL`, `LC_MESSAGES`, `LANG`; French when none is supported.
   Control Room's « Langue et région » page (lot I-0x) writes the session's locale, as
   `localectl` does; a program follows it at its next start (a live switch can come later:
   `i18n::set_language` already exists for the tests). A missing message in a language falls
   back to French, then shows its key, and the test below keeps that from happening.

4. **Grammar in the translations.** Plurals and agreements are Fluent selectors on the CLDR
   categories (`{ $count -> [one] … *[other] … }`), never `if n == 1` in Rust. Numbers given to a
   message are formatted by Fluent for the language.

5. **« tu » and its English counterpart.** French addresses the user as « tu », as ADR 0017
   says. English uses "you" in a plain, warm and direct tone, contractions allowed ("You're
   offline", "Can't open this folder"), imperatives for actions ("Move to Trash"), sentence case
   for labels, as GNOME's and Apple's English. Sherlock speaks the same way.

6. **Regional formats apart from the language.** Dates, the 12- or 24-hour clock, the decimal
   and thousands separators and the first day of the week come from the region: `LC_TIME` for
   dates and hours, `LC_NUMERIC` for numbers (then `LC_ALL`, `LANG`), read by
   `sherlock_ui::i18n::Region`. English with a French region shows « 22 Nov 2026, 18:02 » with
   the 24-hour clock; French in Canada keeps French words with Canadian formats. The names of
   months and days follow the language; their order and the clock follow the region.

7. **Keyboards and time zones** are settings of the session, not of the language: Control Room
   sets them (keyboard layouts, automatic or manual time zone), the login screen lets the user
   pick the keyboard, and when there are several layouts the bar shows a menu to switch with
   the mouse, as macOS's « Input » menu. No keyboard shortcut switches layouts.

8. **Checked by tests and a tool.** A test of `sherlock-ui` checks that every key exists in
   every language and that every key the code names exists; another that the modules already
   migrated hold no interface text in Rust strings. `just i18n-missing` lists, per language, the
   keys missing and the keys no code uses.

## What this amends in ADR 0017

ADR 0017 keeps its rule for development (English everywhere). Its sentence « The interface that
the user sees stays in French » becomes: the interface is translated, French and English first,
French being the reference language of the author and the fallback; French addresses the user as
« tu ». The texts live in `desktop/sherlock-ui/locales`, not in Rust strings. ADR 0017 gets a
line pointing here once this ADR is accepted.

## Consequences

- Lot I-01 brings this ADR, the `i18n` module (`t!`, `Tr`, `Region`) and the checks, with the
  shared formats (`texts::short_date`, `size`, `items`) moved to Fluent (I-01a); Evidence, the
  pilot, is migrated whole in a second pull request (I-01b), with captures in both languages.
- Lots I-02 and after migrate the other programs one by one, each with captures in both
  languages; until a program is migrated it stays in French, and the test lists which modules
  are migrated.
- `.desktop` files get their `Name[en]` and `Comment[en]` keys with each program's lot.
- Strings built by concatenation in Rust must become whole messages: a translator moves words.
- The binary grows by the translations and a few crates (about 300 KB measured for both
  languages and the five crates).

## What would change our mind

- A translation platform the author chooses that does not read Fluent.
- A language whose grammar Fluent cannot express in a message (none known among the planned
  ones).
- A size or start-up cost of the bundles measurable on the reference laptop (today the
  bundles are built once per language, on first use).
