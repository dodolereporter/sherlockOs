//! The games in « Favoris » (lot J-27): one id per line in
//! `$XDG_CONFIG_HOME/sherlockos/games-favorites`, ours, so that a game of any source can be
//! one. A line that is not a game's id is left out.

use std::path::Path;

use games::source::Id;

/// Ids read at most.
const MAX: usize = 1000;

pub fn read(file: &Path) -> Vec<Id> {
    std::fs::read_to_string(file)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| Id::parse(line.trim()))
        .take(MAX)
        .collect()
}

/// Writes them whole or not at all.
pub fn write(file: &Path, favorites: &[Id]) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let text: String = favorites.iter().map(|id| format!("{id}\n")).collect();
    let tmp = file.with_extension("tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn written_then_read_back_without_what_is_not_an_id() {
        let dir = std::env::temp_dir().join(format!("games-favorites-{}", std::process::id()));
        let file = dir.join("sherlockos/games-favorites");
        let ids = [
            Id::parse("steam:620").unwrap(),
            Id::parse("lutris:hades").unwrap(),
        ];
        write(&file, &ids).unwrap();
        assert_eq!(read(&file), ids);
        std::fs::write(&file, "steam:620\n../../etc\nsteam:1;reboot\n").unwrap();
        assert_eq!(read(&file), ids[..1]);
        assert!(read(&dir.join("none")).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
