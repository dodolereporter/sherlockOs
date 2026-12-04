use super::*;
use crate::proton;

/// A home with a native client: two libraries, Manor Lords installed in the first, a game
/// downloading in the second, Proton tools, an account with an owned game not installed.
struct Home {
    dir: PathBuf,
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn write(path: &Path, text: impl AsRef<[u8]>) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn manifest(appid: u32, name: &str, dir: &str, state: u32, extra: &str) -> String {
    format!(
        "\"AppState\"\n{{\n\t\"appid\"\t\t\"{appid}\"\n\t\"name\"\t\t\"{name}\"\n\t\"StateFlags\"\t\t\"{state}\"\n\t\"installdir\"\t\t\"{dir}\"\n{extra}}}\n"
    )
}

fn home(tag: &str) -> Home {
    let dir = std::env::temp_dir().join(format!("games-steam-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let root = dir.join(".local/share/Steam");
    let second = dir.join("Jeux");
    write(
        &root.join("steamapps/libraryfolders.vdf"),
        format!(
            "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t\t\"label\"\t\t\"SSD\"\n\t}}\n\t\"2\"\n\t{{\n\t\t\"path\"\t\t\"relative/path\"\n\t}}\n}}\n",
            root.display(),
            second.display()
        ),
    );
    write(
        &root.join("steamapps/appmanifest_1363080.acf"),
        manifest(
            1363080,
            "Manor Lords",
            "Manor Lords",
            4,
            "\t\"SizeOnDisk\"\t\t\"12000000000\"\n\t\"LastPlayed\"\t\t\"1764000000\"\n",
        ),
    );
    write(
        &root.join("steamapps/appmanifest_1493710.acf"),
        manifest(
            1493710,
            "Proton Experimental",
            "Proton - Experimental",
            4,
            "",
        ),
    );
    write(
        &root.join("steamapps/common/Proton - Experimental/proton"),
        "",
    );
    write(&root.join("steamapps/common/Proton 9.0/proton"), "");
    write(
        &second.join("steamapps/appmanifest_1222670.acf"),
        manifest(
            1222670,
            "Les Sims 4",
            "The Sims 4",
            flags::UPDATE_RUNNING | flags::DOWNLOADING | flags::UPDATE_REQUIRED,
            "\t\"BytesToDownload\"\t\t\"1000\"\n\t\"BytesDownloaded\"\t\t\"250\"\n\t\"BytesToStage\"\t\t\"1000\"\n\t\"BytesStaged\"\t\t\"0\"\n",
        ),
    );
    // A manifest trying to install out of `common`: left out.
    write(
        &second.join("steamapps/appmanifest_9.acf"),
        manifest(9, "Bad", "../..", 4, ""),
    );
    write(
        &root.join("compatibilitytools.d/GE-Proton9-20/compatibilitytool.vdf"),
        "\"compatibilitytools\"\n{\n\t\"compat_tools\"\n\t{\n\t\t\"GE-Proton9-20\"\n\t\t{\n\t\t\t\"display_name\"\t\t\"GE-Proton9-20\"\n\t\t}\n\t}\n}\n",
    );
    write(
        &root.join("config/loginusers.vdf"),
        "\"users\"\n{\n\t\"76561197960265738\"\n\t{\n\t\t\"AccountName\"\t\t\"someone\"\n\t\t\"PersonaName\"\t\t\"Watson\"\n\t\t\"RememberPassword\"\t\t\"1\"\n\t\t\"MostRecent\"\t\t\"1\"\n\t}\n}\n",
    );
    write(
        &root.join("userdata/10/config/localconfig.vdf"),
        "\"UserLocalConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"apps\"\n\t\t\t\t{\n\t\t\t\t\t\"1363080\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"Playtime\"\t\t\"95\"\n\t\t\t\t\t}\n\t\t\t\t\t\"620\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"LastPlayed\"\t\t\"1700000000\"\n\t\t\t\t\t}\n\t\t\t\t\t\"228980\"\n\t\t\t\t\t{\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n",
    );
    write(
        &root.join("appcache/appinfo.vdf"),
        crate::appinfo::tests::file(
            29,
            &[
                (620, "Portal 2", "Game", "Portal 2"),
                (228980, "Steamworks Common Redistributables", "Config", "x"),
                (1222670, "The Sims 4", "Game", "The Sims 4"),
                (1363080, "Manor Lords", "Game", "Manor Lords"),
                (
                    1493710,
                    "Proton Experimental",
                    "Tool",
                    "Proton - Experimental",
                ),
            ],
        ),
    );
    write(
        &root.join("appcache/librarycache/620_library_600x900.jpg"),
        "",
    );
    write(
        &root.join("appcache/librarycache/1363080/library_600x900.jpg"),
        "",
    );
    write(
        &root.join("appcache/librarycache/1222670/0123abcd/library_hero.jpg"),
        "",
    );
    write(
        &dir.join(".steam/registry.vdf"),
        "\"Registry\"\n{\n\t\"HKCU\"\n\t{\n\t\t\"Software\"\n\t\t{\n\t\t\t\"Valve\"\n\t\t\t{\n\t\t\t\t\"Steam\"\n\t\t\t\t{\n\t\t\t\t\t\"RunningAppID\"\t\t\"1363080\"\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n",
    );
    write(
        &root.join("config/config.vdf"),
        "\"InstallConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"CompatToolMapping\"\n\t\t\t\t{\n\t\t\t\t\t\"0\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"name\"\t\t\"proton_experimental\"\n\t\t\t\t\t}\n\t\t\t\t\t\"1222670\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"name\"\t\t\"GE-Proton9-20\"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n",
    );
    Home { dir }
}

#[test]
fn finds_the_client_and_its_libraries() {
    let home = home("libraries");
    let steam = Steam::find(&home.dir).unwrap();
    assert!(!steam.flatpak);
    let libraries = steam.libraries();
    assert_eq!(libraries.len(), 2, "{libraries:?}");
    assert_eq!(libraries[0].label, None);
    assert_eq!(libraries[1].label.as_deref(), Some("SSD"));
    let space = libraries[1].space.unwrap();
    assert!(space.total > 0 && space.free <= space.total);
    assert!(Steam::find(&home.dir.join("nowhere")).is_none());
}

#[test]
fn reads_the_manifests_and_their_state() {
    let home = home("manifests");
    let steam = Steam::find(&home.dir).unwrap();
    let manifests = steam.manifests();
    assert_eq!(manifests.len(), 3);
    let manor = manifests.iter().find(|m| m.appid == 1363080).unwrap();
    assert_eq!(manor.status(), Status::Installed);
    assert_eq!(manor.size_on_disk, 12_000_000_000);
    assert!(manor.folder().ends_with("steamapps/common/Manor Lords"));
    let sims = manifests.iter().find(|m| m.appid == 1222670).unwrap();
    assert_eq!(sims.status(), Status::Downloading);
    assert_eq!(sims.progress(), Some((250, 2000)));
}

#[test]
fn says_what_each_state_means() {
    assert_eq!(Status::of(4), Status::Installed);
    assert_eq!(Status::of(6), Status::Queued);
    assert_eq!(Status::of(1026), Status::Queued);
    assert_eq!(Status::of(1026 | flags::UPDATE_PAUSED), Status::Paused);
    assert_eq!(Status::of(4 | flags::VALIDATING), Status::Validating);
    assert_eq!(Status::of(4 | flags::FILES_MISSING), Status::Damaged);
    assert_eq!(Status::of(flags::UNINSTALLING), Status::Uninstalling);
}

#[test]
fn writes_a_manifest_the_reader_takes_as_queued() {
    let text = install_manifest(620, "Portal 2", "Portal 2");
    let manifest = Manifest::parse(&text, Path::new("/games")).unwrap();
    assert_eq!(manifest.appid, 620);
    assert_eq!(manifest.state, 1026);
    assert_eq!(manifest.status(), Status::Queued);
    assert_eq!(
        manifest.folder(),
        Path::new("/games/steamapps/common/Portal 2")
    );
}

#[test]
fn lists_the_games_of_the_account() {
    let home = home("games");
    let steam = Steam::find(&home.dir).unwrap();
    let account = steam.account().unwrap();
    assert_eq!(account.persona, "Watson");
    assert_eq!(account.folder(), 10);
    assert!(steam.signed_in());
    let games = steam.games();
    let names: Vec<_> = games.iter().map(|g| g.name.as_str()).collect();
    // Manor Lords played last, then Portal 2 (owned, not installed), then the Sims by name;
    // the tools and the redistributables are not games.
    assert_eq!(names, ["Manor Lords", "Portal 2", "The Sims 4"]);
    assert_eq!(games[0].playtime_minutes, 95);
    assert!(games[0].manifest.is_some());
    assert!(games[1].manifest.is_none());
    assert_eq!(games[1].installdir.as_deref(), Some("Portal 2"));
    assert_eq!(steam.running(), Some(1363080));
}

#[test]
fn finds_the_covers_in_every_layout() {
    let home = home("art");
    let steam = Steam::find(&home.dir).unwrap();
    assert!(
        steam
            .art(620, Art::Portrait)
            .unwrap()
            .ends_with("620_library_600x900.jpg")
    );
    assert!(
        steam
            .art(1363080, Art::Portrait)
            .unwrap()
            .ends_with("1363080/library_600x900.jpg")
    );
    assert!(
        steam
            .art(1222670, Art::Hero)
            .unwrap()
            .ends_with("0123abcd/library_hero.jpg")
    );
    assert_eq!(steam.art(1222670, Art::Logo), None);
}

#[test]
fn lists_the_proton_tools_and_the_choice() {
    let home = home("proton");
    let steam = Steam::find(&home.dir).unwrap();
    let tools = proton::tools(&steam);
    let names: Vec<_> = tools.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["proton_experimental", "proton_9", "GE-Proton9-20"]);
    assert_eq!(tools[0].display, "Proton Experimental");
    let config = proton::config_file(&steam);
    assert_eq!(
        proton::chosen(&config, 1222670).as_deref(),
        Some("GE-Proton9-20")
    );
    assert_eq!(
        proton::chosen(&config, 620).as_deref(),
        Some("proton_experimental")
    );
}

#[test]
fn signed_out_without_a_remembered_account() {
    let home = home("signed-out");
    let steam = Steam::find(&home.dir).unwrap();
    write(
        &steam.root.join("config/loginusers.vdf"),
        "\"users\"\n{\n\t\"76561197960265738\"\n\t{\n\t\t\"MostRecent\"\t\t\"1\"\n\t}\n}\n",
    );
    assert!(!steam.signed_in());
    std::fs::remove_file(steam.root.join("config/loginusers.vdf")).unwrap();
    assert!(!steam.signed_in());
    assert!(steam.account().is_none());
}
