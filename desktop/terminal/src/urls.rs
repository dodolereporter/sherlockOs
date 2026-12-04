//! The links of the grid: found under the pointer on the line it wraps into, without the
//! punctuation that ends a sentence. Only the web and mail open (`sherlock_app::outside`).

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Direction, Point};
use alacritty_terminal::term::Term;
use alacritty_terminal::term::search::{Match, RegexIter, RegexSearch};

/// What starts a link, then what it goes on with: no space, quote, bracket nor control.
const PATTERN: &str = "(https?://|mailto:|file://|ftp://)[^\\s<>\"'`{}|\\\\^\u{0}-\u{1f}\u{7f}]+";

/// The search of links, built once.
pub struct Links(Option<RegexSearch>);

impl Default for Links {
    fn default() -> Self {
        Self(RegexSearch::new(PATTERN).ok())
    }
}

/// A link found: where it lies, and its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub range: Match,
    pub url: String,
}

/// `text` without what follows a link in a sentence: a full stop, a comma, a closing bracket
/// it did not open.
pub fn trimmed(text: &str) -> &str {
    let mut end = text.len();
    loop {
        let Some(last) = text[..end].chars().next_back() else {
            return "";
        };
        let unbalanced = last == ')' && {
            let kept = &text[..end];
            kept.matches(')').count() > kept.matches('(').count()
        };
        if matches!(last, '.' | ',' | ';' | ':' | '!' | '?') || unbalanced {
            end -= last.len_utf8();
        } else {
            return &text[..end];
        }
    }
}

impl Links {
    /// The link at `point`, if one covers it.
    pub fn at<T>(&mut self, term: &Term<T>, point: Point) -> Option<Link> {
        let regex = self.0.as_mut()?;
        if point.line < term.topmost_line() || point.line > term.bottommost_line() {
            return None;
        }
        let start = term.line_search_left(point);
        let end = term.line_search_right(point);
        let found = RegexIter::new(start, end, Direction::Right, term, regex)
            .find(|m| m.contains(&point))?;
        let text = term.bounds_to_string(*found.start(), *found.end());
        let url = trimmed(&text).to_owned();
        // What was cut is ASCII punctuation: one cell each.
        let cut = text.chars().count() - url.chars().count();
        let mut last = *found.end();
        for _ in 0..cut {
            last = if last.column.0 == 0 {
                Point::new(last.line - 1, Column(term.columns().saturating_sub(1)))
            } else {
                Point::new(last.line, last.column - 1)
            };
        }
        if url.is_empty() || point > last {
            return None;
        }
        Some(Link {
            range: *found.start()..=last,
            url,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sentence_s_punctuation_is_not_the_link_s() {
        assert_eq!(trimmed("https://example.org."), "https://example.org");
        assert_eq!(
            trimmed("https://example.org/a_(b)"),
            "https://example.org/a_(b)"
        );
        assert_eq!(trimmed("https://example.org/a)."), "https://example.org/a");
        assert_eq!(trimmed("https://x.org/?q=1,"), "https://x.org/?q=1");
    }
}
