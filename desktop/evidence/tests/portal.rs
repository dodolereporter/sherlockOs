//! Files given to a sandboxed application and taken from one through the document portal
//! (lot E-19), on a bus of the tests with a fake portal.

#[cfg(test)]
mod support;

#[cfg(test)]
mod tests {
    use super::support::portal::Bus;
    use evidence::portal::{export_on, is_document, retrieve_on};

    #[test]
    fn files_go_through_the_portal_by_descriptors_and_come_back_by_key() {
        let bus = Bus::start();
        let client = bus.connect();
        let dir = std::env::temp_dir().join(format!("evidence-portal-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (dir.join("photo.png"), dir.join("note.txt"));
        std::fs::write(&a, "png").unwrap();
        std::fs::write(&b, "note").unwrap();
        let key = export_on(&client, &[a.clone(), b.clone()]).expect("a key");
        assert!(!key.is_empty());
        // The other application knows only the key.
        let other = bus.connect();
        assert_eq!(retrieve_on(&other, &key), Some(vec![a, b]));
        assert_eq!(retrieve_on(&other, "unknown"), None);
        assert_eq!(retrieve_on(&other, ""), None);
        assert!(!is_document(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
