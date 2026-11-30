//! The bar against a fake application that exports its menus with `com.canonical.dbusmenu`, on
//! a private bus started by the test (its own `dbus-daemon`, never the user's bus): the tree
//! read, a click on an entry sent as `Event` « clicked », a change announced, and an
//! application that never answers, which leaves the bar free. Then the same against a fake GTK
//! application that exports its menu bar with `org.gtk.Menus` and `org.gtk.Actions` (D-36e).

// In a test module: the helpers may unwrap like the tests (clippy.toml).
#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::io::{BufRead, BufReader};
    use std::path::PathBuf;
    use std::process::{Child, Command, Stdio};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use bar::app::{Bar, Message};
    use bar::dbusmenu::{self, Toggle};
    use bar::source::workspaces::{AppMenu, Desktop, GtkActions as Paths};
    use iced::futures::StreamExt;
    use zbus::object_server::SignalEmitter;
    use zbus::zvariant::{OwnedValue, Value};

    /// A private bus: its own `dbus-daemon`, socket in a folder of its own, killed on drop.
    struct Bus {
        daemon: Child,
        address: String,
        dir: PathBuf,
    }

    impl Bus {
        fn start(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("bar-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let config = dir.join("bus.conf");
            std::fs::write(
                &config,
                format!(
                    "<busconfig><type>session</type><listen>unix:dir={}</listen>\
                     <auth>EXTERNAL</auth><policy context=\"default\">\
                     <allow send_destination=\"*\" eavesdrop=\"true\"/><allow eavesdrop=\"true\"/>\
                     <allow own=\"*\"/></policy></busconfig>",
                    dir.display()
                ),
            )
            .unwrap();
            let mut daemon = Command::new("dbus-daemon")
                .arg(format!("--config-file={}", config.display()))
                .args(["--nofork", "--print-address"])
                .stdout(Stdio::piped())
                .spawn()
                .expect("dbus-daemon (package dbus-daemon) is needed by these tests");
            let mut address = String::new();
            let stdout = daemon.stdout.take().unwrap();
            BufReader::new(stdout).read_line(&mut address).unwrap();
            Self {
                daemon,
                address: address.trim().to_owned(),
                dir,
            }
        }

        /// A connection with the bar's time limit on every call.
        fn connect(&self) -> zbus::Connection {
            zbus::block_on(async {
                zbus::connection::Builder::address(self.address.as_str())
                    .unwrap()
                    .method_timeout(dbusmenu::TIMEOUT)
                    .build()
                    .await
                    .unwrap()
            })
        }
    }

    impl Drop for Bus {
        fn drop(&mut self) {
            let _ = self.daemon.kill();
            let _ = self.daemon.wait();
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    use bar::dbusmenu::Node;

    fn node(id: i32, properties: &[(&str, Value<'_>)], children: Vec<Node>) -> Node {
        let properties = properties
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.try_to_owned().unwrap()))
            .collect();
        let children = children
            .into_iter()
            .map(|c| OwnedValue::try_from(Value::from(c)).unwrap())
            .collect();
        (id, properties, children)
    }

    /// Kate's « Fichier » and « Affichage », as Kate 25.04 exports them (trimmed).
    fn kate_menus() -> Node {
        let file = node(
            1,
            &[
                ("label", Value::from("_Fichier")),
                ("children-display", Value::from("submenu")),
            ],
            vec![
                node(
                    2,
                    &[
                        ("label", Value::from("_Nouveau")),
                        ("shortcut", Value::from(vec![vec!["Control", "N"]])),
                    ],
                    vec![],
                ),
                node(4, &[("type", Value::from("separator"))], vec![]),
                node(
                    6,
                    &[
                        ("label", Value::from("_Récemment ouvert(s)")),
                        ("children-display", Value::from("submenu")),
                        ("enabled", Value::from(false)),
                    ],
                    vec![],
                ),
                node(
                    192,
                    &[
                        ("label", Value::from("Ouvrir un _dossier...")),
                        (
                            "shortcut",
                            Value::from(vec![vec!["Control", "T"], vec!["O"]]),
                        ),
                    ],
                    vec![],
                ),
            ],
        );
        let view = node(
            38,
            &[
                ("label", Value::from("Afficha_ge")),
                ("children-display", Value::from("submenu")),
            ],
            vec![node(
                40,
                &[
                    ("label", Value::from("Afficher la _barre latérale")),
                    ("toggle-type", Value::from("checkmark")),
                    ("toggle-state", Value::from(1i32)),
                ],
                vec![],
            )],
        );
        node(
            0,
            &[("children-display", Value::from("submenu"))],
            vec![file, view],
        )
    }

    /// What the fake application was told.
    #[derive(Default)]
    struct Seen {
        events: Vec<(i32, String)>,
        shown: Vec<i32>,
    }

    struct Menus {
        seen: Arc<Mutex<Seen>>,
        /// Never answers: the application hangs.
        hangs: bool,
    }

    #[zbus::interface(name = "com.canonical.dbusmenu")]
    impl Menus {
        async fn get_layout(
            &self,
            parent: i32,
            _depth: i32,
            _names: Vec<String>,
        ) -> zbus::fdo::Result<(u32, Node)> {
            if self.hangs {
                iced::futures::future::pending::<()>().await;
            }
            let root = kate_menus();
            let found = if parent == 0 {
                root
            } else {
                let children = root.2.into_iter().filter_map(|c| {
                    let c: Node = c.try_into().ok()?;
                    (c.0 == parent).then_some(c)
                });
                children.into_iter().next().unwrap()
            };
            Ok((7, found))
        }

        fn about_to_show(&self, id: i32) -> bool {
            self.seen.lock().unwrap().shown.push(id);
            false
        }

        fn event(&self, id: i32, event: String, _data: OwnedValue, _timestamp: u32) {
            self.seen.lock().unwrap().events.push((id, event));
        }

        #[zbus(signal)]
        async fn layout_updated(
            emitter: &SignalEmitter<'_>,
            revision: u32,
            parent: i32,
        ) -> zbus::Result<()>;
    }

    /// The fake application on `bus`, its menus at `/MenuBar/1`.
    ///
    /// The menus are served from the connection's builder, which returns once zbus listens for
    /// method calls. Added later with `object_server().at()`, they would be served by a task
    /// that only starts listening a moment afterwards: a call sent meanwhile was lost, and the
    /// first `GetLayout` timed out (seen in the CI).
    fn application(bus: &Bus, hangs: bool) -> (zbus::Connection, AppMenu, Arc<Mutex<Seen>>) {
        let seen = Arc::new(Mutex::new(Seen::default()));
        let menus = Menus {
            seen: Arc::clone(&seen),
            hangs,
        };
        let app = zbus::block_on(async {
            zbus::connection::Builder::address(bus.address.as_str())
                .unwrap()
                .method_timeout(dbusmenu::TIMEOUT)
                .serve_at("/MenuBar/1", menus)
                .unwrap()
                .build()
                .await
                .unwrap()
        });
        let address = AppMenu {
            service: app.unique_name().unwrap().to_string(),
            path: String::from("/MenuBar/1"),
            gtk: None,
        };
        (app, address, seen)
    }

    #[test]
    fn the_menus_are_read_and_a_click_reaches_the_application() {
        let bus = Bus::start("dbusmenu-click");
        let (_app, address, seen) = application(&bus, false);
        let client = bus.connect();
        let root = zbus::block_on(dbusmenu::layout(&client, &address, 0)).unwrap();
        let labels: Vec<_> = root.children.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(labels, ["Fichier", "Affichage"]);
        let file = &root.children[0];
        assert!(file.opens());
        assert_eq!(file.children[0].keys.as_deref(), Some("Ctrl+N"));
        assert!(file.children[1].separator);
        assert!(!file.children[2].enabled && file.children[2].opens());
        assert_eq!(file.children[3].label, "Ouvrir un dossier...");
        assert_eq!(file.children[3].keys.as_deref(), Some("Ctrl+T, O"));
        assert_eq!(root.find(40).unwrap().toggle, Toggle::Check(true));

        // The bar shows them, then a click on « Nouveau » goes to Kate as « clicked ».
        let mut state = Bar::default();
        let _ = state.update(Message::Surface(iced::window::Id::unique()));
        let mut desktop = Desktop::placeholder(None, Some("Sans titre — Kate"));
        desktop.menu = Some(address.clone());
        let _ = state.update(Message::Desktop(desktop));
        assert_eq!(state.global.address.as_ref(), Some(&address));
        let _ = state.update(Message::AppMenuRead(address.clone(), 0, Ok(root.clone())));
        assert_eq!(state.global.tops().len(), 2);
        let _ = state.update(Message::OpenAppMenu(1));
        assert!(!state.app_menu_open(), "opens once Kate has filled it");
        let shown = zbus::block_on(dbusmenu::about_to_show(&client, &address, 1)).unwrap();
        assert!(!shown);
        let file = zbus::block_on(dbusmenu::layout(&client, &address, 1)).unwrap();
        let _ = state.update(Message::AppMenuRead(address.clone(), 1, Ok(file)));
        assert!(state.app_menu_open());
        // A disabled entry does nothing; « Nouveau » is sent, and the menu closes.
        let _ = state.update(Message::PickEntry(0, 2));
        assert!(state.app_menu_open());
        let picked = state.picked(0, 0);
        assert_eq!(picked, Some((address.clone(), 2)));
        let _ = state.update(Message::PickEntry(0, 0));
        assert!(!state.app_menu_open());
        // What the task of the click sends.
        let (menu, id) = picked.unwrap();
        zbus::block_on(dbusmenu::clicked(&client, &menu, id)).unwrap();
        let seen = seen.lock().unwrap();
        assert_eq!(seen.events, [(2, String::from("clicked"))]);
        assert_eq!(seen.shown, [1]);
    }

    #[test]
    fn a_change_of_the_menus_is_announced() {
        let bus = Bus::start("dbusmenu-change");
        let (app, address, _) = application(&bus, false);
        let client = bus.connect();
        let (sender, received) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut changes = dbusmenu::changes(client, address);
            while iced::futures::executor::block_on(changes.next()).is_some() {
                if sender.send(()).is_err() {
                    return;
                }
            }
        });
        // The stream listens once its match rule is in place: the change is announced until
        // it is heard, for 5 s at most.
        let emitter = SignalEmitter::new(&app, "/MenuBar/1").unwrap();
        let heard = (0..25).any(|_| {
            zbus::block_on(Menus::layout_updated(&emitter, 8, 0)).unwrap();
            received.recv_timeout(Duration::from_millis(200)).is_ok()
        });
        assert!(heard, "LayoutUpdated reaches the bar");
    }

    #[test]
    fn an_application_that_does_not_answer_freezes_nothing() {
        let bus = Bus::start("dbusmenu-hang");
        let (_app, address, _) = application(&bus, true);
        let client = bus.connect();
        let started = Instant::now();
        let read = zbus::block_on(dbusmenu::layout(&client, &address, 0));
        assert!(read.is_err(), "the call gives up");
        let waited = started.elapsed();
        assert!(
            waited < dbusmenu::TIMEOUT + Duration::from_secs(1),
            "{waited:?}"
        );
        // The bar shows the name alone, and goes on.
        let mut state = Bar::default();
        let mut desktop = Desktop::placeholder(None, Some("Kate"));
        desktop.menu = Some(address.clone());
        let _ = state.update(Message::Desktop(desktop));
        let error = read.unwrap_err().to_string();
        let _ = state.update(Message::AppMenuRead(address, 0, Err(error)));
        assert!(state.global.root.is_none() && !state.app_menu_open());
        assert_eq!(state.app_name().as_deref(), Some("Kate"));
    }

    // A GTK application (lot D-36e): its menu bar with org.gtk.Menus, its actions with
    // org.gtk.Actions, at the paths GTK gives them.

    const MENUBAR: &str = "/org/example/Editor/menus/menubar";
    const APP: &str = "/org/example/Editor";
    const WINDOW: &str = "/org/example/Editor/window/1";

    type Attributes = HashMap<String, OwnedValue>;

    fn attributes(pairs: &[(&str, Value<'_>)]) -> Attributes {
        let owned = pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.try_to_owned().unwrap()));
        owned.collect()
    }

    fn label(text: &str, more: &[(&str, Value<'_>)]) -> Attributes {
        let mut entry = attributes(more);
        entry.insert(
            String::from("label"),
            Value::from(text).try_to_owned().unwrap(),
        );
        entry
    }

    fn link(kind: &str, group: u32, menu: u32) -> (&str, Value<'static>) {
        let kind = if kind == "section" {
            ":section"
        } else {
            ":submenu"
        };
        (kind, Value::from((group, menu)))
    }

    /// A text editor's « Fichier » and « Affichage », in two groups, as GTK exports them.
    fn editor_menus(empty: bool) -> Vec<(u32, u32, Vec<Attributes>)> {
        if empty {
            // A GTK application without a menu bar exports an empty one.
            return vec![(0, 0, Vec::new())];
        }
        let action = |name: &str| ("action", Value::from(name.to_owned()));
        let accel = |keys: &str| ("accel", Value::from(keys.to_owned()));
        vec![
            (
                0,
                0,
                vec![
                    label("_Fichier", &[link("submenu", 0, 1)]),
                    label("_Affichage", &[link("submenu", 0, 2)]),
                ],
            ),
            (
                0,
                1,
                vec![
                    attributes(&[link("section", 0, 3)]),
                    attributes(&[link("section", 1, 0)]),
                ],
            ),
            (
                0,
                3,
                vec![
                    label("_Nouveau", &[action("app.new"), accel("<Primary>n")]),
                    label("_Ouvrir…", &[action("win.open"), accel("<Primary>o")]),
                    label("Imprimer", &[action("win.print")]),
                    label(
                        "Exporter",
                        &[
                            action("win.export"),
                            ("hidden-when", Value::from("action-missing")),
                        ],
                    ),
                ],
            ),
            (
                0,
                2,
                vec![
                    label("Plein écran", &[action("win.fullscreen"), accel("F11")]),
                    attributes(&[link("section", 0, 4)]),
                ],
            ),
            (
                0,
                4,
                vec![
                    label(
                        "Clair",
                        &[action("app.style"), ("target", Value::from("light"))],
                    ),
                    label(
                        "Sombre",
                        &[action("app.style"), ("target", Value::from("dark"))],
                    ),
                ],
            ),
            (
                1,
                0,
                vec![label(
                    "_Quitter",
                    &[action("app.quit"), accel("<Primary>q")],
                )],
            ),
        ]
    }

    /// What the fake GTK application was told: groups started and ended, actions run.
    #[derive(Default)]
    struct GtkSeen {
        started: Vec<u32>,
        ended: Vec<u32>,
        activated: Vec<(String, String, Vec<OwnedValue>)>,
    }

    struct GtkMenus {
        seen: Arc<Mutex<GtkSeen>>,
        empty: bool,
    }

    #[zbus::interface(name = "org.gtk.Menus")]
    impl GtkMenus {
        fn start(&self, groups: Vec<u32>) -> Vec<(u32, u32, Vec<Attributes>)> {
            self.seen.lock().unwrap().started.extend(&groups);
            let menus = editor_menus(self.empty).into_iter();
            menus.filter(|(g, _, _)| groups.contains(g)).collect()
        }

        fn end(&self, groups: Vec<u32>) {
            self.seen.lock().unwrap().ended.extend(groups);
        }
    }

    type Described = HashMap<String, (bool, zbus::zvariant::Signature, Vec<OwnedValue>)>;

    struct GtkActions {
        seen: Arc<Mutex<GtkSeen>>,
        path: &'static str,
    }

    #[zbus::interface(name = "org.gtk.Actions")]
    impl GtkActions {
        fn describe_all(&self) -> Described {
            let none = zbus::zvariant::Signature::Unit;
            let state = |v: Value<'_>| vec![v.try_to_owned().unwrap()];
            let actions = if self.path == APP {
                vec![
                    ("new", (true, none.clone(), vec![])),
                    ("quit", (true, none.clone(), vec![])),
                    ("style", (true, none, state(Value::from("dark")))),
                ]
            } else {
                vec![
                    ("open", (true, none.clone(), vec![])),
                    ("print", (false, none.clone(), vec![])),
                    ("fullscreen", (true, none, state(Value::from(false)))),
                ]
            };
            let actions = actions.into_iter().map(|(k, v)| (k.to_owned(), v));
            actions.collect()
        }

        fn activate(&self, name: String, parameter: Vec<OwnedValue>, _platform: Attributes) {
            let path = self.path.to_owned();
            self.seen
                .lock()
                .unwrap()
                .activated
                .push((path, name, parameter));
        }

        #[zbus(signal)]
        async fn changed(
            emitter: &SignalEmitter<'_>,
            removals: Vec<String>,
            enabled: HashMap<String, bool>,
            states: HashMap<String, OwnedValue>,
            additions: Described,
        ) -> zbus::Result<()>;
    }

    /// The fake GTK application on `bus`, its menu bar empty if `empty`.
    fn gtk_application(bus: &Bus, empty: bool) -> (zbus::Connection, AppMenu, Arc<Mutex<GtkSeen>>) {
        let seen = Arc::new(Mutex::new(GtkSeen::default()));
        let menus = GtkMenus {
            seen: Arc::clone(&seen),
            empty,
        };
        let actions = |path| GtkActions {
            seen: Arc::clone(&seen),
            path,
        };
        let app = zbus::block_on(async {
            zbus::connection::Builder::address(bus.address.as_str())
                .unwrap()
                .serve_at(MENUBAR, menus)
                .unwrap()
                .serve_at(APP, actions(APP))
                .unwrap()
                .serve_at(WINDOW, actions(WINDOW))
                .unwrap()
                .build()
                .await
                .unwrap()
        });
        let address = AppMenu {
            service: app.unique_name().unwrap().to_string(),
            path: String::from(MENUBAR),
            gtk: Some(Paths {
                application: String::from(APP),
                window: String::from(WINDOW),
            }),
        };
        (app, address, seen)
    }

    #[test]
    fn a_gtk_menu_bar_is_read_and_an_entry_runs_its_action() {
        let bus = Bus::start("gtk-menus");
        let (_app, address, seen) = gtk_application(&bus, false);
        let client = bus.connect();
        let root = zbus::block_on(dbusmenu::layout(&client, &address, 0)).unwrap();
        let tops: Vec<_> = root.children.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(tops, ["Fichier", "Affichage"]);
        // The two groups were read, then let go.
        {
            let seen = seen.lock().unwrap();
            assert_eq!(seen.started, [0, 1]);
            assert_eq!(seen.ended, [0, 1]);
        }
        let entries = |item: &bar::dbusmenu::Item| -> Vec<(String, bool, Option<String>, Toggle)> {
            let shown = item.shown().map(|i| {
                let label = if i.separator {
                    String::from("—")
                } else {
                    i.label.clone()
                };
                (label, i.enabled, i.keys.clone(), i.toggle)
            });
            shown.collect()
        };
        let entry = |label: &str, enabled: bool, keys: Option<&str>, toggle: Toggle| {
            (label.to_owned(), enabled, keys.map(String::from), toggle)
        };
        // Its sections apart, « Exporter » left out with its action missing, « Imprimer »
        // disabled with its action.
        assert_eq!(
            entries(&root.children[0]),
            [
                entry("Nouveau", true, Some("Ctrl+N"), Toggle::None),
                entry("Ouvrir…", true, Some("Ctrl+O"), Toggle::None),
                entry("Imprimer", false, None, Toggle::None),
                entry("—", true, None, Toggle::None),
                entry("Quitter", true, Some("Ctrl+Q"), Toggle::None),
            ]
        );
        // A boolean state is a check mark, a state with targets radio dots.
        assert_eq!(
            entries(&root.children[1]),
            [
                entry("Plein écran", true, Some("F11"), Toggle::Check(false)),
                entry("—", true, None, Toggle::None),
                entry("Clair", true, None, Toggle::Radio(false)),
                entry("Sombre", true, None, Toggle::Radio(true)),
            ]
        );

        // The bar shows them; « Quitter » and « Clair » run their actions where they are.
        let mut state = Bar::default();
        let _ = state.update(Message::Surface(iced::window::Id::unique()));
        let mut desktop = Desktop::placeholder(None, Some("Éditeur de texte"));
        desktop.menu = Some(address.clone());
        let _ = state.update(Message::Desktop(desktop));
        let _ = state.update(Message::AppMenuRead(address.clone(), 0, Ok(root.clone())));
        assert_eq!(state.global.tops().len(), 2);
        let file = root.children[0].id;
        let _ = state.update(Message::OpenAppMenu(file));
        let read = zbus::block_on(dbusmenu::layout(&client, &address, file)).unwrap();
        let _ = state.update(Message::AppMenuRead(address.clone(), file, Ok(read)));
        assert!(state.app_menu_open());
        let (menu, quit) = state.picked(0, 4).unwrap();
        assert_eq!(menu, address);
        let quit = root.find(quit).unwrap().action.clone().unwrap();
        zbus::block_on(bar::gmenu::activate(&client, &menu, &quit)).unwrap();
        let light = root.children[1].children[2].action.clone().unwrap();
        zbus::block_on(bar::gmenu::activate(&client, &menu, &light)).unwrap();
        let open = root.children[0].children[1].action.clone().unwrap();
        zbus::block_on(bar::gmenu::activate(&client, &menu, &open)).unwrap();
        let seen = seen.lock().unwrap();
        let activated: Vec<_> = seen
            .activated
            .iter()
            .map(|(path, name, parameter)| {
                let parameter: Vec<String> = parameter
                    .iter()
                    .map(|p| String::try_from(p.try_clone().unwrap()).unwrap())
                    .collect();
                (path.as_str(), name.as_str(), parameter)
            })
            .collect();
        assert_eq!(
            activated,
            [
                (APP, "quit", vec![]),
                (APP, "style", vec![String::from("light")]),
                (WINDOW, "open", vec![]),
            ]
        );
    }

    #[test]
    fn a_gtk_application_without_a_menu_bar_leaves_the_name_alone() {
        let bus = Bus::start("gtk-empty");
        let (_app, address, _) = gtk_application(&bus, true);
        let client = bus.connect();
        let root = zbus::block_on(dbusmenu::layout(&client, &address, 0)).unwrap();
        assert!(root.children.is_empty());
        let mut state = Bar::default();
        let mut desktop = Desktop::placeholder(None, Some("Calculatrice"));
        desktop.menu = Some(address.clone());
        let _ = state.update(Message::Desktop(desktop));
        let _ = state.update(Message::AppMenuRead(address.clone(), 0, Ok(root)));
        assert!(state.global.tops().is_empty());
        assert_eq!(state.app_name().as_deref(), Some("Calculatrice"));
        // An address where nothing is exported: an error, and the name alone too.
        let gone = AppMenu {
            path: String::from("/nowhere"),
            ..address.clone()
        };
        let mut desktop = Desktop::placeholder(None, Some("Calculatrice"));
        desktop.menu = Some(gone.clone());
        let _ = state.update(Message::Desktop(desktop));
        let read = zbus::block_on(dbusmenu::layout(&client, &gone, 0));
        let error = read.unwrap_err().to_string();
        let _ = state.update(Message::AppMenuRead(gone, 0, Err(error)));
        assert!(state.global.root.is_none() && !state.app_menu_open());
        assert_eq!(state.app_name().as_deref(), Some("Calculatrice"));
    }

    #[test]
    fn a_change_of_gtk_actions_is_announced() {
        let bus = Bus::start("gtk-change");
        let (app, address, _) = gtk_application(&bus, false);
        let client = bus.connect();
        let (sender, received) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut changes = dbusmenu::changes(client, address);
            while iced::futures::executor::block_on(changes.next()).is_some() {
                if sender.send(()).is_err() {
                    return;
                }
            }
        });
        // The window's actions, at another path than the menus.
        let emitter = SignalEmitter::new(&app, WINDOW).unwrap();
        let heard = (0..25).any(|_| {
            let enabled = HashMap::from([(String::from("print"), true)]);
            let changed =
                GtkActions::changed(&emitter, vec![], enabled, HashMap::new(), HashMap::new());
            zbus::block_on(changed).unwrap();
            received.recv_timeout(Duration::from_millis(200)).is_ok()
        });
        assert!(heard, "Changed reaches the bar");
    }
}
