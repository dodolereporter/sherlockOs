//! « Demander à Sherlock » in the right-click menu (lot A-32): what he is asked about the
//! selection, by what the selection holds. Each entry opens Sherlock's panel with the paths in
//! the request (`sherlock_ui::ask`); nothing is read or changed here.

use std::path::Path;

use sherlock_ui::ask::About;
use sherlock_ui::texts::evidence as t;

use crate::listing::Kind;

/// The extensions of the documents that « Résumer » reads.
const DOCUMENTS: [&str; 12] = [
    "pdf", "txt", "md", "rtf", "doc", "docx", "odt", "epub", "html", "htm", "ods", "odp",
];

/// Whether `path` is a document Sherlock can summarize, by its extension.
pub fn is_document(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| DOCUMENTS.iter().any(|d| d.eq_ignore_ascii_case(e)))
}

/// The entries offered for items of these kinds: « Résumer » for documents, « Ranger ce dossier »
/// for one folder, « Convertir… » for files; the others for any selection.
pub fn offered<'a>(items: impl IntoIterator<Item = (Kind, &'a Path)>) -> Vec<About> {
    let items: Vec<(Kind, &Path)> = items.into_iter().collect();
    if items.is_empty() {
        return Vec::new();
    }
    let files = items.iter().filter(|(k, _)| *k == Kind::File).count();
    let documents = items
        .iter()
        .filter(|(k, p)| *k == Kind::File && is_document(p))
        .count();
    let one_folder = items.len() == 1 && items[0].0 == Kind::Folder;
    let mut offered = vec![About::Explain];
    if documents > 0 {
        offered.push(About::Summarize);
    }
    if one_folder {
        offered.push(About::Tidy);
    }
    offered.push(About::Rename);
    if files > 0 {
        offered.push(About::Convert);
    }
    offered.push(About::Duplicates);
    offered
}

/// The label of an entry.
pub fn label(about: About) -> &'static str {
    match about {
        About::Explain => t::ASK_EXPLAIN,
        About::Summarize => t::ASK_SUMMARIZE,
        About::Tidy => t::ASK_TIDY,
        About::Rename => t::ASK_RENAME,
        About::Convert => t::ASK_CONVERT,
        About::Duplicates => t::ASK_DUPLICATES,
    }
    .get()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_entries_follow_what_is_selected() {
        let report = Path::new("/home/camille/rapport.PDF");
        let photo = Path::new("/home/camille/photo.jpg");
        let folder = Path::new("/home/camille/Photos");
        use About::*;
        assert_eq!(
            offered([(Kind::File, report)]),
            [Explain, Summarize, Rename, Convert, Duplicates]
        );
        assert_eq!(
            offered([(Kind::File, photo)]),
            [Explain, Rename, Convert, Duplicates]
        );
        assert_eq!(
            offered([(Kind::Folder, folder)]),
            [Explain, Tidy, Rename, Duplicates]
        );
        // Two folders: no single one to tidy.
        assert_eq!(
            offered([(Kind::Folder, folder), (Kind::Folder, folder)]),
            [Explain, Rename, Duplicates]
        );
        assert!(offered([]).is_empty());
    }
}
