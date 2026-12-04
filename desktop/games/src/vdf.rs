//! Valve's KeyValues text format (`.vdf`, `.acf`): read within bounds, and written back the way
//! the client writes it (tabs, quoted keys and values), for the manifests and `config.vdf`.

/// Nesting of a file, its entries, at most: a file beyond is not one of Steam's.
const MAX_DEPTH: usize = 32;
const MAX_ENTRIES: usize = 200_000;

/// A value: a text, or a map whose keys keep their order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Vdf {
    Text(String),
    Map(Vec<(String, Vdf)>),
}

impl Vdf {
    /// An empty map.
    pub fn map() -> Self {
        Self::Map(Vec::new())
    }

    /// The value of `key`, whatever its case (Steam writes `apps` and `Apps`, `HKCU` and `hkcu`).
    pub fn get(&self, key: &str) -> Option<&Vdf> {
        self.entries()
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v)
    }

    /// The value at the end of `keys`.
    pub fn path(&self, keys: &[&str]) -> Option<&Vdf> {
        keys.iter().try_fold(self, |value, key| value.get(key))
    }

    /// The text at the end of `keys`.
    pub fn text_at(&self, keys: &[&str]) -> Option<&str> {
        self.path(keys).and_then(Vdf::text)
    }

    /// A number at the end of `keys`.
    pub fn number_at(&self, keys: &[&str]) -> Option<u64> {
        self.text_at(keys).and_then(|t| t.trim().parse().ok())
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            Self::Map(_) => None,
        }
    }

    pub fn entries(&self) -> &[(String, Vdf)] {
        match self {
            Self::Map(entries) => entries,
            Self::Text(_) => &[],
        }
    }

    /// The map at `key`, made if missing (a text there is replaced by a map), whatever its case.
    pub fn map_mut(&mut self, key: &str) -> &mut Vdf {
        if !matches!(self, Self::Map(_)) {
            *self = Self::map();
        }
        match self {
            Self::Map(entries) => {
                let index = match entries
                    .iter()
                    .position(|(k, _)| k.eq_ignore_ascii_case(key))
                {
                    Some(index) => index,
                    None => {
                        entries.push((key.to_owned(), Self::map()));
                        entries.len() - 1
                    }
                };
                let value = &mut entries[index].1;
                if !matches!(value, Self::Map(_)) {
                    *value = Self::map();
                }
                value
            }
            other => other,
        }
    }

    /// Sets `key` to `value`, in place when it is there (its case kept), last otherwise.
    pub fn set(&mut self, key: &str, value: Vdf) {
        if let Self::Text(_) = self {
            *self = Self::map();
        }
        if let Self::Map(entries) = self {
            match entries
                .iter_mut()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
            {
                Some(entry) => entry.1 = value,
                None => entries.push((key.to_owned(), value)),
            }
        }
    }

    /// Removes `key`, whatever its case.
    pub fn remove(&mut self, key: &str) {
        if let Self::Map(entries) = self {
            entries.retain(|(k, _)| !k.eq_ignore_ascii_case(key));
        }
    }
}

/// A file: one root key and its value (`"AppState" { … }`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub key: String,
    pub value: Vdf,
}

impl Document {
    pub fn new(key: &str, value: Vdf) -> Self {
        Self {
            key: key.to_owned(),
            value,
        }
    }
}

enum Token {
    Open,
    Close,
    Text(String),
}

fn tokens(text: &str) -> Option<Vec<Token>> {
    let mut tokens = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if tokens.len() > 2 * MAX_ENTRIES {
            return None;
        }
        match c {
            '{' => tokens.push(Token::Open),
            '}' => tokens.push(Token::Close),
            '/' if chars.peek() == Some(&'/') => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            '"' => {
                let mut word = String::new();
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' => match chars.next() {
                            Some('n') => word.push('\n'),
                            Some('t') => word.push('\t'),
                            Some(other) => word.push(other),
                            None => break,
                        },
                        other => word.push(other),
                    }
                }
                tokens.push(Token::Text(word));
            }
            // A conditional such as `[$WIN32]` after a value: left out.
            '[' => {
                for c in chars.by_ref() {
                    if c == ']' {
                        break;
                    }
                }
            }
            c if c.is_whitespace() => {}
            c => {
                let mut word = String::from(c);
                while let Some(&next) = chars.peek() {
                    if next.is_whitespace() || matches!(next, '{' | '}' | '"') {
                        break;
                    }
                    word.push(next);
                    chars.next();
                }
                tokens.push(Token::Text(word));
            }
        }
    }
    Some(tokens)
}

fn map(tokens: &mut std::vec::IntoIter<Token>, depth: usize) -> Option<Vdf> {
    if depth > MAX_DEPTH {
        return None;
    }
    let mut entries = Vec::new();
    loop {
        let key = match tokens.next() {
            Some(Token::Text(key)) => key,
            Some(Token::Close) | None => return Some(Vdf::Map(entries)),
            Some(Token::Open) => return None,
        };
        let value = match tokens.next()? {
            Token::Text(text) => Vdf::Text(text),
            Token::Open => map(tokens, depth + 1)?,
            Token::Close => return None,
        };
        entries.push((key, value));
    }
}

/// Reads a file's text: its root key and value. `None` when it is not KeyValues.
pub fn parse(text: &str) -> Option<Document> {
    let mut tokens = tokens(text)?.into_iter();
    let Some(Token::Text(key)) = tokens.next() else {
        return None;
    };
    let value = match tokens.next()? {
        Token::Open => map(&mut tokens, 1)?,
        Token::Text(text) => Vdf::Text(text),
        Token::Close => return None,
    };
    Some(Document { key, value })
}

fn quoted(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn write_value(out: &mut String, key: &str, value: &Vdf, depth: usize) {
    let indent = "\t".repeat(depth);
    out.push_str(&indent);
    quoted(out, key);
    match value {
        Vdf::Text(text) => {
            out.push_str("\t\t");
            quoted(out, text);
            out.push('\n');
        }
        Vdf::Map(entries) => {
            out.push('\n');
            out.push_str(&indent);
            out.push_str("{\n");
            for (k, v) in entries {
                write_value(out, k, v, depth + 1);
            }
            out.push_str(&indent);
            out.push_str("}\n");
        }
    }
}

/// The text of a document, as Steam's client writes it.
pub fn write(document: &Document) -> String {
    let mut out = String::new();
    write_value(&mut out, &document.key, &document.value, 0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = r#"
"AppState"
{
	"appid"		"1363080"
	"name"		"Manor \"Lords\""
	"StateFlags"		"4"
	// a comment
	"UserConfig"
	{
		"language"		"english"
	}
	"Bare"	value [$LINUX]
}
"#;

    #[test]
    fn reads_a_manifest() {
        let doc = parse(MANIFEST).unwrap();
        assert_eq!(doc.key, "AppState");
        assert_eq!(doc.value.text_at(&["APPID"]), Some("1363080"));
        assert_eq!(doc.value.text_at(&["name"]), Some("Manor \"Lords\""));
        assert_eq!(doc.value.number_at(&["stateflags"]), Some(4));
        assert_eq!(
            doc.value.text_at(&["userconfig", "language"]),
            Some("english")
        );
        assert_eq!(doc.value.text_at(&["Bare"]), Some("value"));
    }

    #[test]
    fn writes_what_it_reads() {
        let doc = parse(MANIFEST).unwrap();
        let again = parse(&write(&doc)).unwrap();
        assert_eq!(doc, again);
        assert!(write(&doc).starts_with("\"AppState\"\n{\n\t\"appid\"\t\t\"1363080\"\n"));
    }

    #[test]
    fn refuses_what_is_not_keyvalues() {
        assert!(parse("").is_none());
        assert!(parse("{ }").is_none());
        assert!(parse("\"a\" { \"b\" }").is_none());
        let deep = format!("\"a\" {}{}", "{ \"k\" ".repeat(40), "}".repeat(41));
        assert!(parse(&deep).is_none());
    }

    #[test]
    fn edits_in_place() {
        let mut doc = parse(MANIFEST).unwrap();
        doc.value.set("stateflags", Vdf::Text("1026".into()));
        doc.value
            .map_mut("CompatToolMapping")
            .map_mut("42")
            .set("name", Vdf::Text("proton_9".into()));
        doc.value.remove("UserConfig");
        let text = write(&doc);
        assert!(text.contains("\"StateFlags\"\t\t\"1026\""));
        assert!(!text.contains("UserConfig"));
        let again = parse(&text).unwrap();
        assert_eq!(
            again.value.text_at(&["compattoolmapping", "42", "name"]),
            Some("proton_9")
        );
    }
}
