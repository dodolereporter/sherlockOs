//! Client of GTK's menu bars (lot D-36e): `org.gtk.Menus`, the menus a GTK 3 or 4 application
//! exports (GMenuModel), and `org.gtk.Actions`, the actions their entries run (GActionGroup).
//! The compositor says where, for each window (`gtk_menu` of `sherlock_shell_v1`); the menus are
//! read into the same tree as `com.canonical.dbusmenu`'s, and drawn by the same code.
//!
//! - **Menus.** `Start` on group 0 of the menu bar gives its menus; the sections and submenus
//!   they link to may be in other groups, asked in turn, then `End` on all of them. The bar
//!   reads the whole tree each time, so it never stays subscribed: an application changes its
//!   menus between two reads, and the bar reads them again before a menu opens.
//! - **Actions.** `DescribeAll` on the application's actions (`app.`) and the window's (`win.`)
//!   gives whether each can run and its state: a boolean state is a check mark, a state of the
//!   type of the entry's target a radio dot, on when they are equal. `Changed` of either says
//!   the states changed: the bar reads the tree again.
//! - **Sections** are flattened with a separator between them, as GTK draws them. An entry
//!   whose `hidden-when` says `action-missing`, `action-disabled` (when so) or `macos-menubar`
//!   (a menu bar of the system, as ours) is left out.
//! - **Bounds.** As for dbusmenu (`dbusmenu::MAX_ENTRIES` and the others), and 16 groups.

use std::collections::{BTreeSet, HashMap};

use zbus::Connection;
use zbus::zvariant::{OwnedValue, Signature, Value};

use crate::dbusmenu::{self, Item, Toggle};
use crate::source::workspaces::AppMenu;

/// The interfaces.
pub const MENUS: &str = "org.gtk.Menus";
pub const ACTIONS: &str = "org.gtk.Actions";
/// Groups of menus read at most.
pub const MAX_GROUPS: usize = 16;

/// The menus of one group, by (group, menu): the attributes of each entry.
type Menus = HashMap<(u32, u32), Vec<HashMap<String, OwnedValue>>>;
/// What `Start` gives for each menu: its group, its id and its entries.
type Started = (u32, u32, Vec<HashMap<String, OwnedValue>>);
/// Actions by full name (`app.quit`): whether it can run, and its state.
type Actions = HashMap<String, (bool, Option<Target>)>;

/// What an entry runs: the action's full name (`app.quit`, `win.zoom`) and its target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Action {
    pub name: String,
    pub target: Option<Target>,
}

/// A target or a state the bar can compare and send back: the basic types.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Bool(bool),
    Byte(u8),
    I16(i16),
    U16(u16),
    I32(i32),
    U32(u32),
    I64(i64),
    U64(u64),
    Str(String),
}

impl Target {
    /// `None` for another type (a double, a structure): the entry cannot run.
    fn of(value: &Value<'_>) -> Option<Self> {
        Some(match value {
            Value::Value(inner) => return Self::of(inner),
            Value::Bool(v) => Self::Bool(*v),
            Value::U8(v) => Self::Byte(*v),
            Value::I16(v) => Self::I16(*v),
            Value::U16(v) => Self::U16(*v),
            Value::I32(v) => Self::I32(*v),
            Value::U32(v) => Self::U32(*v),
            Value::I64(v) => Self::I64(*v),
            Value::U64(v) => Self::U64(*v),
            Value::Str(v) => Self::Str(v.as_str().to_owned()),
            _ => return None,
        })
    }

    fn value(&self) -> Value<'_> {
        match self {
            Self::Bool(v) => Value::from(*v),
            Self::Byte(v) => Value::from(*v),
            Self::I16(v) => Value::from(*v),
            Self::U16(v) => Value::from(*v),
            Self::I32(v) => Value::from(*v),
            Self::U32(v) => Value::from(*v),
            Self::I64(v) => Value::from(*v),
            Self::U64(v) => Value::from(*v),
            Self::Str(v) => Value::from(v.as_str()),
        }
    }
}

/// The tree under `parent`, read whole: ids follow the order of the entries.
pub async fn layout(bus: &Connection, menu: &AppMenu, parent: i32) -> zbus::Result<Item> {
    let menus = read_menus(bus, menu).await?;
    let mut actions = Actions::new();
    if let Some(gtk) = &menu.gtk {
        for (prefix, path) in [("app.", &gtk.application), ("win.", &gtk.window)] {
            match describe(bus, &menu.service, path).await {
                Ok(described) => actions.extend(
                    described
                        .into_iter()
                        .map(|(name, action)| (format!("{prefix}{name}"), action)),
                ),
                Err(error) => tracing::debug!(%error, path, "GTK actions not read"),
            }
        }
    }
    let root = tree(&menus, &actions);
    if parent == 0 {
        return Ok(root);
    }
    let found = root.find(parent).cloned();
    found.ok_or_else(|| zbus::Error::Failure(format!("no menu {parent} any more")))
}

/// Runs `action` of the application at `menu`: `Activate` on its group of actions.
pub async fn activate(bus: &Connection, menu: &AppMenu, action: &Action) -> zbus::Result<()> {
    let gtk = menu.gtk.as_ref();
    let group = gtk.and_then(|gtk| {
        let app = action
            .name
            .strip_prefix("app.")
            .map(|n| (&gtk.application, n));
        app.or_else(|| action.name.strip_prefix("win.").map(|n| (&gtk.window, n)))
    });
    let Some((path, name)) = group.filter(|(path, _)| !path.is_empty()) else {
        return Err(zbus::Error::Failure(format!(
            "no group for {}",
            action.name
        )));
    };
    let parameter: Vec<Value<'_>> = action.target.iter().map(Target::value).collect();
    let platform: HashMap<&str, Value<'_>> = HashMap::new();
    bus.call_method(
        Some(menu.service.as_str()),
        path.as_str(),
        Some(ACTIONS),
        "Activate",
        &(name, parameter, platform),
    )
    .await?;
    Ok(())
}

/// The menus of every group the menu bar links to, subscribed then released at once.
async fn read_menus(bus: &Connection, menu: &AppMenu) -> zbus::Result<Menus> {
    let mut menus = Menus::new();
    let mut asked = BTreeSet::new();
    let mut next = vec![0u32];
    let mut read = Ok(());
    while let Some(group) = next.pop() {
        if asked.len() == MAX_GROUPS || !asked.insert(group) {
            continue;
        }
        let reply = bus
            .call_method(
                Some(menu.service.as_str()),
                menu.path.as_str(),
                Some(MENUS),
                "Start",
                &(vec![group],),
            )
            .await;
        let started: zbus::Result<Vec<Started>> = reply.and_then(|r| r.body().deserialize());
        match started {
            Ok(started) => {
                for (group, id, entries) in started {
                    let links = entries.iter().flat_map(|e| [section(e), submenu(e)]);
                    next.extend(links.flatten().map(|(g, _)| g));
                    menus.insert((group, id), entries);
                }
            }
            Err(error) => {
                read = Err(error);
                break;
            }
        }
    }
    let groups: Vec<u32> = asked.into_iter().collect();
    let ended = bus
        .call_method(
            Some(menu.service.as_str()),
            menu.path.as_str(),
            Some(MENUS),
            "End",
            &(groups,),
        )
        .await;
    if let Err(error) = ended {
        tracing::debug!(%error, "End not answered");
    }
    read.map(|()| menus)
}

/// The actions at `path`, by short name.
async fn describe(
    bus: &Connection,
    service: &str,
    path: &str,
) -> zbus::Result<HashMap<String, (bool, Option<Target>)>> {
    if path.is_empty() {
        return Ok(HashMap::new());
    }
    let reply = bus
        .call_method(Some(service), path, Some(ACTIONS), "DescribeAll", &())
        .await?;
    let described: HashMap<String, (bool, Signature, Vec<OwnedValue>)> =
        reply.body().deserialize()?;
    let actions = described.into_iter().map(|(name, (enabled, _, state))| {
        let state = state.first().and_then(|s| Target::of(s));
        (name, (enabled, state))
    });
    Ok(actions.collect())
}

/// The (group, menu) of a link of an entry.
fn link(entry: &HashMap<String, OwnedValue>, name: &str) -> Option<(u32, u32)> {
    let value = entry.get(name)?.try_clone().ok()?;
    <(u32, u32)>::try_from(value).ok()
}

fn section(entry: &HashMap<String, OwnedValue>) -> Option<(u32, u32)> {
    link(entry, ":section")
}

fn submenu(entry: &HashMap<String, OwnedValue>) -> Option<(u32, u32)> {
    link(entry, ":submenu")
}

fn text(entry: &HashMap<String, OwnedValue>, name: &str) -> Option<String> {
    match &**entry.get(name)? {
        Value::Str(s) => Some(s.as_str().to_owned()),
        _ => None,
    }
}

/// The tree of a menu bar: the menu (0, 0) and what it links to.
fn tree(menus: &Menus, actions: &Actions) -> Item {
    let mut build = Build {
        menus,
        actions,
        next: 1,
        budget: dbusmenu::MAX_ENTRIES,
    };
    Item {
        id: 0,
        submenu: true,
        children: build.entries((0, 0), 0, 0),
        ..Item::default()
    }
}

struct Build<'a> {
    menus: &'a Menus,
    actions: &'a Actions,
    /// Id of the next entry.
    next: i32,
    /// Entries still allowed, separators included.
    budget: usize,
}

impl Build<'_> {
    fn id(&mut self) -> i32 {
        self.budget = self.budget.saturating_sub(1);
        let id = self.next;
        self.next = self.next.saturating_add(1);
        id
    }

    fn separator(&mut self) -> Item {
        Item {
            id: self.id(),
            separator: true,
            ..Item::default()
        }
    }

    /// The entries of the menu `key`, its sections flattened: `depth` levels of submenus and
    /// `nest` of sections above it.
    fn entries(&mut self, key: (u32, u32), depth: usize, nest: usize) -> Vec<Item> {
        let mut out = Vec::new();
        let mut after_section = false;
        for entry in self.menus.get(&key).into_iter().flatten() {
            if self.budget == 0 {
                break;
            }
            if let Some(inner) = section(entry) {
                if nest == dbusmenu::MAX_DEPTH {
                    continue;
                }
                let mut items = self.entries(inner, depth, nest + 1);
                if !items.is_empty() && !out.is_empty() && self.budget > 0 {
                    out.push(self.separator());
                }
                out.append(&mut items);
                after_section = !out.is_empty();
                continue;
            }
            if self.hidden(entry) {
                continue;
            }
            if after_section && self.budget > 0 {
                out.push(self.separator());
                after_section = false;
            }
            if self.budget > 0 {
                out.push(self.entry(entry, depth));
            }
        }
        out
    }

    fn hidden(&self, entry: &HashMap<String, OwnedValue>) -> bool {
        let action = text(entry, "action").map(|name| self.actions.get(&name));
        match text(entry, "hidden-when").as_deref() {
            Some("action-missing") => action.is_some_and(|a| a.is_none()),
            Some("action-disabled") => action.is_some_and(|a| a.is_none_or(|a| !a.0)),
            Some("macos-menubar") => true,
            _ => false,
        }
    }

    fn entry(&mut self, entry: &HashMap<String, OwnedValue>, depth: usize) -> Item {
        let label: String = text(entry, "label")
            .unwrap_or_default()
            .chars()
            .take(dbusmenu::MAX_LABEL_CHARS)
            .collect();
        let mut item = Item {
            id: self.id(),
            label: dbusmenu::strip_mnemonic(&label),
            enabled: false,
            ..Item::default()
        };
        if let Some(menu) = submenu(entry) {
            item.submenu = true;
            item.enabled = true;
            if depth < dbusmenu::MAX_DEPTH {
                item.children = self.entries(menu, depth + 1, 0);
            }
            return item;
        }
        item.keys = text(entry, "accel").and_then(|accel| keys(&accel));
        let Some(name) = text(entry, "action") else {
            return item;
        };
        // A target of a type the bar cannot send back: the entry shows, disabled.
        let target = match entry.get("target") {
            Some(value) => match Target::of(value) {
                Some(target) => Some(target),
                None => return item,
            },
            None => None,
        };
        if let Some((enabled, state)) = self.actions.get(&name) {
            item.enabled = *enabled;
            item.toggle = match (&target, state) {
                (Some(target), Some(state)) => Toggle::Radio(target == state),
                (None, Some(Target::Bool(on))) => Toggle::Check(*on),
                _ => Toggle::None,
            };
        }
        item.action = Some(Action { name, target });
        item
    }
}

/// The shortcut of a GTK accelerator (`<Primary><Shift>n`) as the menu writes it.
fn keys(accel: &str) -> Option<String> {
    let mut combination = Vec::new();
    let mut rest = accel;
    while let Some(after) = rest.strip_prefix('<') {
        let (modifier, tail) = after.split_once('>')?;
        let name = match modifier.to_ascii_lowercase().as_str() {
            "primary" | "control" | "ctrl" | "ctl" => "Control",
            "shift" => "Shift",
            "alt" | "mod1" => "Alt",
            "super" | "meta" | "hyper" => "Super",
            _ => return None,
        };
        combination.push(name.to_owned());
        rest = tail;
    }
    if rest.is_empty() || combination.len() >= dbusmenu::MAX_KEYS {
        return None;
    }
    combination.push(rest.chars().take(dbusmenu::MAX_KEY_CHARS).collect());
    Some(sherlock_ui::strings::top_bar::shortcut(&[combination]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_accelerator_is_written_as_the_menu_writes_it() {
        assert_eq!(keys("<Primary>q").as_deref(), Some("Ctrl+Q"));
        assert_eq!(keys("<Control><Alt>n").as_deref(), Some("Ctrl+Alt+N"));
        assert_eq!(keys("F11").as_deref(), Some("F11"));
        assert_eq!(keys("<Alt>Left").as_deref(), Some("Alt+←"));
        assert_eq!(keys("<Primary>"), None);
        assert_eq!(keys("<Nope>x"), None);
        assert_eq!(keys("<Primary"), None);
    }
}
