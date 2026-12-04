//! Inquiry's menus in the bar (lot T-02): « Fichier », « Édition », « Affichage », « Fenêtre »,
//! as on the Terminal board, exported with `com.canonical.dbusmenu` on the session bus at
//! `/MenuBar` and registered with the bar's `com.canonical.AppMenu.Registrar`, as Evidence's
//! (`evidence::menubar`, whose server this follows). A click comes back as the `Action` its
//! shortcut runs.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use iced::futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use sherlock_ui::terminal::text as t;
use zbus::object_server::SignalEmitter;
use zbus::zvariant::{OwnedValue, Value};
use zbus::{Connection, fdo};

use crate::input::Action;

/// Where the menus are exported.
pub const PATH: &str = "/MenuBar";
/// The registrar of the session, and its object.
const REGISTRAR: &str = "com.canonical.AppMenu.Registrar";
const REGISTRAR_PATH: &str = "/com/canonical/AppMenu/Registrar";

/// What the entries depend on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct State {
    pub sidebar: bool,
}

/// The first state of the menus: the subscription starts once, whatever it holds.
pub struct Start(pub State);

impl std::hash::Hash for Start {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        "menubar".hash(state);
    }
}

/// One entry of the tree.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub id: i32,
    pub label: &'static str,
    pub action: Option<Action>,
    pub enabled: bool,
    pub separator: bool,
    /// `Some(on)` for an entry with a check mark.
    pub check: Option<bool>,
    /// Key names as D-Bus menus give them, such as `["Control", "c"]`.
    pub keys: &'static [&'static str],
    pub children: Vec<Node>,
}

fn entry(id: i32, label: &'static str, action: Action, keys: &'static [&'static str]) -> Node {
    Node {
        id,
        label,
        action: Some(action),
        enabled: true,
        separator: false,
        check: None,
        keys,
        children: Vec::new(),
    }
}

fn separator(id: i32) -> Node {
    Node {
        separator: true,
        action: None,
        ..entry(id, "", Action::NewTab, &[])
    }
}

fn menu(id: i32, label: &'static str, children: Vec<Node>) -> Node {
    Node {
        action: None,
        children,
        ..entry(id, label, Action::NewTab, &[])
    }
}

fn checked(node: Node, on: bool) -> Node {
    Node {
        check: Some(on),
        ..node
    }
}

/// The menus for `state`. The ids are fixed: an id names the same entry whatever the state.
pub fn tree(state: &State) -> Node {
    let file = menu(
        1,
        t::MENU_FILE.get(),
        vec![
            entry(
                10,
                t::NEW_TAB.get(),
                Action::NewTab,
                &["Control", "Shift", "t"],
            ),
            entry(
                11,
                t::ACTION_NEW_WINDOW.get(),
                Action::NewWindow,
                &["Control", "Shift", "n"],
            ),
            separator(12),
            entry(
                13,
                t::CLOSE_PANE.get(),
                Action::ClosePane,
                &["Control", "Shift", "w"],
            ),
        ],
    );
    let edit = menu(
        2,
        t::MENU_EDIT.get(),
        vec![
            entry(20, t::COPY.get(), Action::Copy, &["Control", "Shift", "c"]),
            entry(
                21,
                t::PASTE.get(),
                Action::Paste,
                &["Control", "Shift", "v"],
            ),
            entry(
                22,
                t::SELECT_ALL.get(),
                Action::SelectAll,
                &["Control", "Shift", "a"],
            ),
            separator(23),
            entry(
                24,
                t::SEARCH.get(),
                Action::Search,
                &["Control", "Shift", "f"],
            ),
            entry(
                25,
                t::ACTION_HISTORY.get(),
                Action::History,
                &["Control", "r"],
            ),
            separator(26),
            entry(27, t::ACTION_COPY_OUTPUT.get(), Action::CopyOutput, &[]),
            entry(
                28,
                t::CLEAR.get(),
                Action::ClearHistory,
                &["Control", "Shift", "k"],
            ),
        ],
    );
    let view = menu(
        3,
        t::MENU_VIEW.get(),
        vec![
            checked(
                entry(
                    30,
                    t::SIDEBAR.get(),
                    Action::ToggleSidebar,
                    &["Control", "Shift", "b"],
                ),
                state.sidebar,
            ),
            entry(
                31,
                t::HINT_PALETTE_ENTRY.get(),
                Action::Palette,
                &["Control", "k"],
            ),
            separator(32),
            entry(
                33,
                t::ACTION_ZOOM_IN.get(),
                Action::ZoomIn,
                &["Control", "plus"],
            ),
            entry(
                34,
                t::ACTION_ZOOM_OUT.get(),
                Action::ZoomOut,
                &["Control", "minus"],
            ),
            entry(
                35,
                t::ACTION_ZOOM_RESET.get(),
                Action::ZoomReset,
                &["Control", "0"],
            ),
        ],
    );
    let window = menu(
        4,
        t::MENU_WINDOW.get(),
        vec![
            entry(
                40,
                t::SPLIT_RIGHT.get(),
                Action::SplitRight,
                &["Control", "Shift", "d"],
            ),
            entry(
                41,
                t::SPLIT_DOWN.get(),
                Action::SplitDown,
                &["Control", "Shift", "e"],
            ),
            separator(42),
            entry(43, t::NEXT_TAB.get(), Action::NextTab, &["Control", "Tab"]),
            entry(
                44,
                t::PREVIOUS_TAB.get(),
                Action::PreviousTab,
                &["Control", "Shift", "Tab"],
            ),
            separator(45),
            entry(
                46,
                t::ACTION_ASK.get(),
                Action::Ask,
                &["Control", "Shift", "s"],
            ),
            entry(
                47,
                t::EXPLAIN.get(),
                Action::Explain,
                &["Control", "Shift", "x"],
            ),
        ],
    );
    menu(0, "", vec![file, edit, view, window])
}

impl Node {
    fn find(&self, id: i32) -> Option<&Node> {
        if self.id == id {
            return Some(self);
        }
        self.children.iter().find_map(|c| c.find(id))
    }

    /// The node as `GetLayout` gives it: `(ia{sv}av)`, children to `depth` (-1: all).
    fn layout(
        &self,
        depth: i32,
    ) -> zbus::Result<(i32, HashMap<String, OwnedValue>, Vec<OwnedValue>)> {
        let mut properties: HashMap<String, OwnedValue> = HashMap::new();
        let mut put = |name: &str, value: Value<'_>| -> zbus::Result<()> {
            properties.insert(name.to_owned(), value.try_to_owned()?);
            Ok(())
        };
        if self.separator {
            put("type", Value::from("separator"))?;
        } else if self.id != 0 {
            put("label", Value::from(self.label))?;
        }
        if !self.enabled {
            put("enabled", Value::from(false))?;
        }
        if let Some(on) = self.check {
            put("toggle-type", Value::from("checkmark"))?;
            put("toggle-state", Value::from(i32::from(on)))?;
        }
        if !self.keys.is_empty() {
            put("shortcut", Value::from(vec![self.keys.to_vec()]))?;
        }
        if !self.children.is_empty() {
            put("children-display", Value::from("submenu"))?;
        }
        let mut children = Vec::new();
        if depth != 0 {
            for child in &self.children {
                let node = child.layout(depth - 1)?;
                children.push(OwnedValue::try_from(Value::from(node))?);
            }
        }
        Ok((self.id, properties, children))
    }
}

/// The exported menus: the state they show, and where a click goes.
struct Menus {
    state: Arc<Mutex<(u32, State)>>,
    clicks: UnboundedSender<Action>,
}

type Layout = (i32, HashMap<String, OwnedValue>, Vec<OwnedValue>);

#[zbus::interface(name = "com.canonical.dbusmenu")]
impl Menus {
    fn get_layout(
        &self,
        parent: i32,
        depth: i32,
        _names: Vec<String>,
    ) -> fdo::Result<(u32, Layout)> {
        let (revision, state) = self
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let root = tree(&state);
        let node = root
            .find(parent)
            .ok_or_else(|| fdo::Error::InvalidArgs(format!("no entry {parent}")))?;
        let layout = node
            .layout(depth)
            .map_err(|e| fdo::Error::Failed(e.to_string()))?;
        Ok((revision, layout))
    }

    fn get_group_properties(
        &self,
        ids: Vec<i32>,
        _names: Vec<String>,
    ) -> fdo::Result<Vec<(i32, HashMap<String, OwnedValue>)>> {
        let state = self
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .1
            .clone();
        let root = tree(&state);
        let nodes = ids.iter().filter_map(|id| root.find(*id));
        let properties = nodes.map(|n| n.layout(0).map(|(id, properties, _)| (id, properties)));
        properties
            .collect::<zbus::Result<_>>()
            .map_err(|e| fdo::Error::Failed(e.to_string()))
    }

    fn event(&self, id: i32, event_id: String, _data: OwnedValue, _timestamp: u32) {
        if event_id != "clicked" {
            return;
        }
        let state = self
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .1
            .clone();
        let root = tree(&state);
        let action = root
            .find(id)
            .filter(|n| n.enabled)
            .and_then(|n| n.action.clone());
        if let Some(action) = action {
            tracing::debug!(id, ?action, "menu entry clicked in the bar");
            let _ = self.clicks.unbounded_send(action);
        }
    }

    fn about_to_show(&self, _id: i32) -> bool {
        false
    }

    #[zbus(property)]
    fn version(&self) -> u32 {
        3
    }

    #[zbus(property)]
    fn status(&self) -> String {
        String::from("normal")
    }

    #[zbus(signal)]
    async fn layout_updated(
        emitter: &SignalEmitter<'_>,
        revision: u32,
        parent: i32,
    ) -> zbus::Result<()>;
}

/// The menus served on a bus: a new state changes what they show.
#[derive(Clone)]
pub struct MenuBar {
    bus: Connection,
    state: Arc<Mutex<(u32, State)>>,
}

impl MenuBar {
    /// The unique name of the connection that exports the menus.
    pub fn service(&self) -> String {
        self.bus
            .unique_name()
            .map(ToString::to_string)
            .unwrap_or_default()
    }

    /// Exports the menus on a connection made from `builder` and registers them when a
    /// registrar answers there. The clicks come on the receiver.
    ///
    /// Served from the builder (lot Q-59b), which returns once zbus reads the calls of the
    /// menus: the bar reads them as soon as they are registered, and a call that came before
    /// zbus subscribed was lost.
    pub async fn serve(
        builder: zbus::connection::Builder<'_>,
        state: State,
    ) -> zbus::Result<(Self, UnboundedReceiver<Action>)> {
        let (clicks, receiver) = unbounded();
        let shared = Arc::new(Mutex::new((1, state)));
        let menus = Menus {
            state: Arc::clone(&shared),
            clicks,
        };
        let bus = builder.serve_at(PATH, menus)?.build().await?;
        let registrar = fdo::DBusProxy::new(&bus).await?;
        let name = zbus::names::BusName::try_from(REGISTRAR)?;
        if registrar.name_has_owner(name).await? {
            // Under Wayland the window id names nothing: the compositor finds the window by
            // the process of this connection.
            bus.call_method(
                Some(REGISTRAR),
                REGISTRAR_PATH,
                Some(REGISTRAR),
                "RegisterWindow",
                &(0u32, zbus::zvariant::ObjectPath::try_from(PATH)?),
            )
            .await?;
            tracing::info!("menus registered with the bar");
        } else {
            tracing::debug!("no menu registrar on the session bus: menus exported only");
        }
        Ok((Self { bus, state: shared }, receiver))
    }

    /// Shows `state`; when it changed, the bar is told the menus changed.
    pub fn update(&self, state: State) {
        let revision = {
            let mut shared = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            if shared.1 == state {
                return;
            }
            shared.0 = shared.0.wrapping_add(1);
            shared.1 = state;
            shared.0
        };
        let bus = self.bus.clone();
        let told = async move {
            let Ok(emitter) = SignalEmitter::new(&bus, PATH) else {
                return;
            };
            if let Err(error) = Menus::layout_updated(&emitter, revision, 0).await {
                tracing::debug!(%error, "LayoutUpdated not sent");
            }
        };
        self.bus.executor().spawn(told, "menubar-updated").detach();
    }
}

/// What the menus tell the application.
#[derive(Clone)]
pub enum Event {
    /// The menus are served: their handle, for the state.
    Ready(MenuBar),
    Click(Action),
}

impl std::fmt::Debug for Event {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Ready(_) => f.write_str("Ready"),
            Self::Click(action) => f.debug_tuple("Click").field(action).finish(),
        }
    }
}

static ENABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The application exports its menus: `main` says so. Tests never take the session bus.
pub fn enable() {
    ENABLED.store(true, std::sync::atomic::Ordering::Relaxed);
}

pub fn enabled() -> bool {
    ENABLED.load(std::sync::atomic::Ordering::Relaxed)
}

/// Serves the menus on the session bus with `state`, then gives the clicks. Without a session
/// bus, nothing: Evidence keeps its own shortcuts and right-click menu.
pub fn events(state: State) -> iced::futures::stream::BoxStream<'static, Event> {
    use iced::futures::{FutureExt, StreamExt, stream};
    let served = async move {
        let builder =
            zbus::connection::Builder::session()?.method_timeout(std::time::Duration::from_secs(5));
        MenuBar::serve(builder, state).await
    };
    served
        .map(|served| match served {
            Ok((menubar, clicks)) => stream::once(async move { Event::Ready(menubar) })
                .chain(clicks.map(Event::Click))
                .boxed(),
            Err(error) => {
                tracing::warn!(%error, "the menus are not exported to the bar");
                stream::empty().boxed()
            }
        })
        .flatten_stream()
        .boxed()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_board_s_four_menus_and_the_sidebar_s_check() {
        let root = tree(&State { sidebar: true });
        let labels: Vec<_> = root.children.iter().map(|m| m.label).collect();
        assert_eq!(labels, ["Fichier", "Édition", "Affichage", "Fenêtre"]);
        assert_eq!(root.find(30).unwrap().check, Some(true));
        assert_eq!(root.find(31).unwrap().action, Some(Action::Palette));
        let (_, properties, _) = root.find(10).unwrap().layout(0).unwrap();
        let shortcut: Vec<Vec<String>> = properties["shortcut"]
            .try_clone()
            .unwrap()
            .try_into()
            .unwrap();
        assert_eq!(shortcut, [["Control", "Shift", "t"]]);
        assert_eq!(
            tree(&State { sidebar: false }).find(30).unwrap().check,
            Some(false)
        );
    }
}
