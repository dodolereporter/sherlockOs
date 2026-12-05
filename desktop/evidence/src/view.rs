//! Application view, matching the Evidence mock-up: title bar, toolbar with breadcrumb,
//! sidebar, listing, preview, status bar, right-click menu.

use iced::widget::{
    Column, Row, button, column, container, image, mouse_area, opaque, pin, row, space, stack, text,
};
use iced::{Alignment, Element, Length, Padding};
use std::time::Duration;

use sherlock_ui::animated::{hoverable, reveal};
use sherlock_ui::component::{self as ui, Trailing};
use sherlock_ui::ellipsis::ellipsis;
use sherlock_ui::evidence as more;
use sherlock_ui::folder;
use sherlock_ui::icon::Icon;
use sherlock_ui::scroll::scroll;
use sherlock_ui::texts::{self, evidence as t};
use sherlock_ui::theme::{self, Tone};
use sherlock_ui::{color, metrics, typography};

use crate::app::{
    App, Command, HintTarget, Location, Menu, MenuItem, Message, RENAME, SEARCH, Sub, ViewMode,
    WindowAction, view_label,
};
use crate::clock;
use crate::devices::Volume;
use crate::git::GitStatus;
use crate::icons::AppIcon;
use crate::listing::{Column as SortColumn, Entry, Kind};
use crate::pathbar::visible;
use crate::preview::{Preview, Real};

mod columns;
mod gallery;
mod grid;
mod path;
mod search;

/// An icon of the theme, `size` square, centered.
fn themed<'a>(icon: &crate::icons::AppIcon, size: f32) -> Element<'a, Message> {
    match icon {
        crate::icons::AppIcon::Vector(handle) => iced::widget::svg(handle.clone())
            .width(size)
            .height(size)
            .into(),
        crate::icons::AppIcon::Raster(handle) => iced::widget::image(handle.clone())
            .width(size)
            .height(size)
            .content_fit(iced::ContentFit::Contain)
            .into(),
    }
}

/// Vertical rule between two panels.
/// The header of a group of the list (lot E-15b): its name, over a rule, a row high.
fn group_header<'a>(label: &'static str) -> Element<'a, Message> {
    container(ui::section_label(label))
        .width(Length::Fill)
        .height(metrics::LIST_ROW_HEIGHT)
        .padding([0.0, metrics::LIST_ROW_PADDING])
        .align_y(Alignment::End)
        .into()
}

fn vline<'a>() -> Element<'a, Message> {
    container(space())
        .width(metrics::BORDER_WIDTH)
        .height(Length::Fill)
        .style(theme::divider)
        .into()
}

/// Secondary text of a cell, without a copy.
fn cell_ref(content: &str, width: f32) -> Element<'_, Message> {
    ui::body(content)
        .color(color::palette().text_secondary)
        .wrapping(text::Wrapping::None)
        .width(width)
        .into()
}

/// Cuts a text to `max` characters, with an ellipsis.
fn elide(text: &str, max: usize) -> std::borrow::Cow<'_, str> {
    match text.char_indices().nth(max.saturating_sub(1)) {
        Some((cut, _)) if text.chars().count() > max => {
            std::borrow::Cow::Owned(format!("{}{}", &text[..cut], t::FOLDED))
        }
        _ => std::borrow::Cow::Borrowed(text),
    }
}

/// Veil of a background colour, for fades.
fn veil<'a>(fill: color::Color, alpha: f32) -> Element<'a, Message> {
    let fill = color::Color { a: alpha, ..fill };
    container(space())
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| theme::veil(fill))
        .into()
}

/// Label and tone of the git status.
fn git_badge(status: GitStatus) -> (&'static str, Tone) {
    match status {
        GitStatus::Modified => (t::GIT_MODIFIED.get(), Tone::Warning),
        GitStatus::New => (t::GIT_NEW.get(), Tone::Success),
        GitStatus::Ignored => (t::GIT_IGNORED.get(), Tone::Neutral),
    }
}

/// Where the menu of « … » starts, in the window: just under the path bar.
pub(crate) fn folded_top() -> f32 {
    metrics::TITLE_BAR_HEIGHT
        + metrics::BORDER_WIDTH
        + (metrics::TOOLBAR_HEIGHT + metrics::BREADCRUMB_HEIGHT) / 2.0
        + metrics::MENU_PADDING
}

impl App {
    pub fn view(&self) -> Element<'_, Message> {
        crate::startup::first(&crate::app::FIRST_VIEW, "first view");
        let now = self.now();
        let panes = self.panes();
        // Right of the sidebar, the window's body is painted; the sidebar is glass, the desktop
        // blurred behind it, as the Finder's (lot UI-12).
        let mut body = Row::new();
        body = body.push(self.list(now, panes.columns));
        // The preview slides in and out from the right edge (lot E-08).
        let level = self.preview_level();
        if level > 0.0 {
            let width = (metrics::PREVIEW_WIDTH * level).round();
            let panel = container(self.preview_panel(now))
                .width(width)
                .height(Length::Fill);
            let panel = if level < 1.0 { panel.clip(true) } else { panel };
            body = body.push(vline()).push(panel);
        }
        let body = container(body.height(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::window);
        let mut middle = Row::new().height(Length::Fill);
        if panes.sidebar {
            // The line beside the glass is translucent: on the window's body, never on the
            // transparent surface, through which the desktop showed on a pixel's width (E-22).
            let line = container(vline()).height(Length::Fill).style(theme::window);
            middle = middle.push(self.sidebar()).push(line);
        }
        let middle = middle.push(body);
        // The window's body is painted here, but under the sidebar: on Wayland its surface
        // starts transparent (lot Q-57).
        let top = column![
            self.title_bar(),
            ui::divider(),
            self.toolbar(),
            ui::divider(),
            self.tab_bar(),
            self.filter_bar(),
        ];
        let bottom = column![ui::divider(), self.status_bar()];
        let page = column![
            container(top).width(Length::Fill).style(theme::window),
            middle,
            container(bottom).width(Length::Fill).style(theme::window),
        ];
        let mut layers: Vec<Element<'_, Message>> = vec![
            container(page)
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
        ];
        // On Wayland the menu is in popups of its own (`popup`); drawn here under winit only.
        if self.menus_in_popups() {
        } else if let Some(menu) = &self.menu {
            let catcher = mouse_area(space().width(Length::Fill).height(Length::Fill))
                .on_press(Message::CloseMenu)
                .on_right_press(Message::Reopen);
            layers.push(opaque(catcher));
            let items = self.menu_items(menu.on_selection);
            let sub = menu.submenu.map(|s| self.submenu_items(s));
            layers.push(self.context_menu(menu, &items, &sub.unwrap_or_default(), true));
        } else if let Some(closing) = &self.closing {
            // Folding back: drawn, its entries no longer answer.
            let (menu, items, sub) = (&closing.menu, &closing.items, &closing.sub);
            layers.push(self.context_menu(menu, items, sub, false));
        }
        if let Some(folded) = self.folded_layer() {
            layers.push(folded);
        }
        if let Some(suggestions) = self.path_suggestions() {
            layers.push(suggestions);
        }
        // On Wayland the sheets are in a popup of their own, over the window (lot UI-12b).
        if !self.menus_in_popups() {
            layers.extend(self.sheet_layers());
        }
        // The pointer is read here rather than from a subscription, whose message would come
        // after a press of the same batch of events: a menu opened right after the pointer
        // moved opens where it is.
        mouse_area(stack(layers)).on_move(Message::Cursor).into()
    }

    /// The sheets and dialogs over the window, with their veils: drawn in it under winit, in
    /// a popup as large as the window on Wayland, the window blurred behind their glass.
    pub(crate) fn sheet_layers(&self) -> Vec<Element<'_, Message>> {
        let mut layers = Vec::new();
        if let Some(sheet) = self.go_to_sheet() {
            layers.push(sheet);
        }
        if let Some(look) = self.quick_look_layer() {
            layers.push(look);
        }
        if self.confirm_empty {
            layers.push(self.dialog());
        }
        if let Some(login) = &self.login {
            layers.push(self.login_sheet(login));
        }
        if let Some((_, _, _, names)) = &self.pending_paste {
            layers.push(self.taken_dialog(names));
        }
        if let Some(search) = &self.chooser {
            layers.push(self.chooser(search));
        }
        layers
    }

    fn title_bar(&self) -> Element<'_, Message> {
        // The icon of Evidence (D-03), its own rounded tile, where the boards draw the badge.
        let icon = sherlock_ui::app_icon::AppIcon::Evidence.at(metrics::APP_BADGE, 1.0);
        let badge = iced::widget::svg(iced::widget::svg::Handle::from_memory(icon.as_bytes()))
            .width(metrics::APP_BADGE)
            .height(metrics::APP_BADGE);
        let controls = ui::window_controls(
            [t::MINIMIZE.get(), t::MAXIMIZE.get(), t::CLOSE.get()],
            [
                Message::Window(WindowAction::Minimize),
                Message::Window(WindowAction::Maximize),
                Message::Window(WindowAction::Close),
            ],
        );
        let line = row![
            badge,
            ui::body(t::APP_NAME).font(typography::UI_SEMIBOLD),
            ui::body(self.location_name()).color(color::palette().text_tertiary),
            space::horizontal(),
            controls,
        ]
        .spacing(metrics::GAP_ICON)
        .align_y(Alignment::Center);
        let (left, right) = metrics::TITLE_BAR_PADDING;
        let bar = container(line)
            .width(Length::Fill)
            .height(metrics::TITLE_BAR_HEIGHT)
            .padding(Padding {
                left,
                right,
                ..Padding::ZERO
            })
            .align_y(Alignment::Center)
            .style(theme::title_bar);
        mouse_area(bar)
            .on_press(Message::Window(WindowAction::Drag))
            .on_double_click(Message::Window(WindowAction::Maximize))
            .into()
    }

    fn toolbar(&self) -> Element<'_, Message> {
        let back = ui::toolbar_button(
            Icon::Back,
            t::BACK.get(),
            self.can_go_back().then_some(Message::Back),
        );
        let back = self.hinted(back, HintTarget::Back);
        let forward = ui::toolbar_button(
            Icon::Chevron,
            t::FORWARD.get(),
            self.can_go_forward().then_some(Message::Forward),
        );
        let forward = self.hinted(forward, HintTarget::Forward);
        // The views, as the Finder's four buttons (lot E-13).
        let views = ui::icon_segmented(
            ViewMode::ALL
                .into_iter()
                .map(|mode| {
                    let glyph = match mode {
                        ViewMode::Icons => Icon::Grid,
                        ViewMode::List => Icon::Rows,
                        ViewMode::Columns => Icon::Columns,
                        ViewMode::Gallery => Icon::Gallery,
                    };
                    let on = self.view_available(mode).then_some(Message::SetView(mode));
                    (glyph, view_label(mode), self.view_mode == mode, on)
                })
                .collect(),
        );
        // How the folder is presented: its sort and its groups (lot E-15b).
        let presentation = ui::toolbar_button(
            Icon::Arrange,
            t::PRESENTATION.get(),
            Some(Message::PresentationMenu),
        );
        let trail = self.path_bar();
        let mut line = row![back, forward, views, presentation, trail]
            .spacing(metrics::GAP_ICON)
            .align_y(Alignment::Center);
        if let Some(branch) = self.repo.as_ref().and_then(|r| r.branch.as_deref()) {
            line = line.push(ui::branch_chip(t::branch(branch)));
        }
        let search: Element<'_, Message> = if self.search_folded() {
            let button =
                ui::toolbar_button(Icon::Search, t::SEARCH.get(), Some(Message::OpenSearch));
            self.hinted(button, HintTarget::Search)
        } else {
            ui::search_field(
                &t::search_placeholder(&self.location_name()),
                &self.search,
                Some(Message::Search),
                SEARCH,
                metrics::SEARCH_WIDTH,
            )
        };
        // The path bar takes the room left between the buttons and the search; at the right
        // end, the button of the preview, lit while it is shown (lot E-08).
        let mut preview = ui::toolbar_button(
            Icon::Inspector,
            t::PREVIEW_BUTTON.get(),
            Some(Message::Run(Command::TogglePreview)),
        );
        if self.show_preview {
            preview = preview.status(button::Status::Pressed);
        }
        let line = line
            .push(search)
            .push(self.hinted(preview, HintTarget::Preview));
        container(line)
            .width(Length::Fill)
            .height(metrics::TOOLBAR_HEIGHT)
            .padding([0.0, metrics::TOOLBAR_PADDING])
            .align_y(Alignment::Center)
            .into()
    }

    /// A toolbar button whose tooltip, on Wayland, is a popup of its own that leaves the
    /// keyboard where it is (lot E-02c); under winit, the tooltip of `sherlock_ui`.
    fn hinted<'a>(
        &self,
        control: ui::Control<'a, Message>,
        target: HintTarget,
    ) -> Element<'a, Message> {
        if !self.menus_in_popups() {
            return control.into();
        }
        mouse_area(control.without_tooltip())
            .on_enter(Message::Hover(Some(target)))
            .on_exit(Message::Hover(None))
            .into()
    }

    /// The deepest favourite that contains the current location: under Documents, Documents
    /// is active. Home is active only for the home folder itself.
    fn active_place(&self) -> Option<usize> {
        let Location::Folder(dir) = &self.location else {
            return None;
        };
        self.config
            .favorites
            .iter()
            .enumerate()
            .filter(|(i, place)| dir.starts_with(&place.path) && (*i > 0 || *dir == place.path))
            .max_by_key(|(_, place)| place.path.components().count())
            .map(|(i, _)| i)
    }

    /// The picture of an item, `size` square: a folder filled, with its face, a file the icon
    /// of its type in the icon theme, else the glyph of its family (lot E-16).
    pub(crate) fn entry_picture<'a>(&self, entry: &Entry, size: f32) -> Element<'a, Message> {
        match entry.kind {
            Kind::Folder => {
                self.folder_picture(crate::places::face(&self.config.faces, &entry.path), size)
            }
            _ => match self.type_icon(entry) {
                Some(icon) => themed(icon, size),
                None => ui::icon(
                    self.type_glyph(entry),
                    size,
                    color::palette().text_secondary,
                )
                .into(),
            },
        }
    }

    /// A folder, `size` square: SherlockOS's own picture when its theme has one, else the
    /// drawing (lot E-16).
    pub(crate) fn folder_picture<'a>(
        &self,
        face: folder::Folder,
        size: f32,
    ) -> Element<'a, Message> {
        match self.folder_icon(face) {
            Some((_, icon)) => themed(icon, size),
            None => folder::icon(face, size),
        }
    }

    fn sidebar(&self) -> Element<'_, Message> {
        let active = self.active_place();
        let mut nav = Column::new().push(ui::nav_section(t::FAVORITES.get()));
        for (i, place) in self.config.favorites.iter().enumerate() {
            let here = Location::Folder(place.path.clone());
            // Existence is checked off the interface thread when a folder loads; an optional
            // favourite (Projets) is hidden when missing, the others are shown disabled.
            let exists = self.available.get(i).copied().unwrap_or(true);
            if place.optional && !exists {
                continue;
            }
            let go = exists.then_some(Message::Go(here));
            let face = crate::places::face(&self.config.faces, &place.path);
            // Its id: a drop on it goes into it (lot E-19).
            nav = nav.push(
                container(ui::nav_item_with(
                    self.folder_picture(face, metrics::ICON_SIZE),
                    place.label,
                    None,
                    active == Some(i),
                    go,
                ))
                .id(crate::app::place_id(Some(i))),
            );
        }
        if !self.volumes.is_empty() {
            nav = nav.push(ui::nav_section(t::DEVICES.get()));
            for volume in &self.volumes {
                nav = nav.push(self.device_item(volume));
            }
        }
        // The file servers of the network (lot E-07): a click connects, the eject button
        // disconnects.
        if !self.servers.is_empty() {
            nav = nav.push(ui::nav_section(t::NETWORK.get()));
            for server in &self.servers {
                let folder = self.mounted.get(&server.host);
                let active = match (folder, &self.location) {
                    (Some(folder), Location::Folder(dir)) => dir.starts_with(folder),
                    _ => false,
                };
                let item = ui::nav_item_owned(
                    Icon::Network,
                    server.name.clone(),
                    None,
                    active,
                    Some(Message::OpenServer(server.host.clone())),
                );
                // A right click offers to connect as someone (lot Q-56), as does the button
                // beside it, even when the guest gets in.
                let item =
                    mouse_area(item).on_right_press(Message::ServerMenu(server.host.clone()));
                let mut line = row![
                    container(item).width(Length::Fill),
                    ui::icon_button(
                        Icon::Person,
                        t::LOGIN_AS.get(),
                        Some(Message::LoginAs(server.host.clone())),
                    )
                ]
                .align_y(Alignment::Center);
                if folder.is_some() {
                    line = line.push(ui::icon_button(
                        Icon::Eject,
                        t::EJECT.get(),
                        Some(Message::EjectServer(server.host.clone())),
                    ));
                }
                let line: Element<'_, Message> = line.into();
                nav = nav.push(line);
            }
        }
        let root = std::path::PathBuf::from("/");
        nav = nav
            .push(ui::nav_section(t::SYSTEM.get()))
            .push(ui::nav_item(
                Icon::SystemDisk,
                t::SYSTEM_DISK,
                None,
                self.location == Location::Folder(root.clone()),
                Some(Message::Go(Location::Folder(root))),
            ));
        if self.config.trash.is_some() {
            let active = self.location == Location::Trash;
            nav = nav.push(
                container(ui::nav_item_with(
                    self.folder_picture(folder::Folder::Trash, metrics::ICON_SIZE),
                    t::TRASH,
                    None,
                    active,
                    Some(Message::Go(Location::Trash)),
                ))
                .id(crate::app::place_id(None)),
            );
        }
        nav = self.tags_section(nav);
        let (top, side, bottom) = metrics::SIDEBAR_PADDING;
        let sidebar = container(scroll(nav).height(Length::Fill))
            .width(metrics::SIDEBAR_WIDTH)
            .height(Length::Fill)
            .padding(Padding {
                top,
                right: side,
                bottom,
                left: side,
            })
            .style(theme::sidebar_glass);
        // Its region asks the compositor for the blur behind it (lot UI-12).
        sherlock_ui::glass::glass(sidebar, 0.0).into()
    }

    /// A volume of the sidebar: its icon, its name, its free space, and an eject button for
    /// a removable medium. A right click opens its menu.
    fn device_item<'a>(&'a self, volume: &'a Volume) -> Element<'a, Message> {
        let active = match (&volume.mount_point, &self.location) {
            (Some(point), Location::Folder(dir)) => dir.starts_with(point),
            _ => false,
        };
        let detail = volume.detail();
        let eject = volume.ejectable.then(|| {
            ui::icon_button(
                Icon::Eject,
                t::EJECT.get(),
                Some(Message::EjectDevice(volume.id.clone())),
            )
        });
        // Room for the name: the item minus its icon, the detail and the eject button.
        let (_, side, _) = metrics::SIDEBAR_PADDING;
        let mut room = metrics::SIDEBAR_WIDTH
            - 2.0 * side
            - 2.0 * metrics::NAV_ITEM_PADDING
            - metrics::ICON_SIZE
            - metrics::GAP_ICON;
        if let Some(detail) = &detail {
            room -= detail.chars().count() as f32 * typography::UI_CHAR_WIDTH + metrics::GAP_ICON;
        }
        if eject.is_some() {
            room -= metrics::ICON_BUTTON;
        }
        let chars = (room / typography::UI_CHAR_WIDTH).max(3.0) as usize;
        let glyph = if volume.locked {
            Icon::Lock
        } else {
            volume.kind.icon()
        };
        let item = ui::nav_item_owned(
            glyph,
            elide(&volume.name, chars).into_owned(),
            detail,
            active,
            Some(Message::OpenDevice(volume.id.clone())),
        );
        let line: Element<'a, Message> = match eject {
            Some(eject) => row![container(item).width(Length::Fill), eject]
                .align_y(Alignment::Center)
                .into(),
            None => item.into(),
        };
        mouse_area(line)
            .on_right_press(Message::DeviceMenu(volume.id.clone()))
            .into()
    }

    /// The listing, with the columns its width leaves room for (`layout`).
    fn list(&self, now: Duration, shown: [bool; 4]) -> Element<'_, Message> {
        let in_trash = self.location == Location::Trash;
        let [w_date, w_size, w_kind, w_last] = metrics::LIST_COLUMNS;
        let header = |label: &str, column: SortColumn, sortable: bool| {
            let sorted = (self.sort.column == column).then_some(self.sort.ascending);
            ui::column_header(label, sorted, sortable.then_some(Message::Sort(column)))
        };
        let (date_label, last_label) = if in_trash {
            (t::COLUMN_DELETED, t::COLUMN_ORIGIN)
        } else {
            (t::COLUMN_MODIFIED, t::COLUMN_GIT)
        };
        let columns = [
            container(header(date_label.get(), SortColumn::Modified, true)).width(w_date),
            container(header(t::COLUMN_SIZE.get(), SortColumn::Size, true)).width(w_size),
            container(header(t::COLUMN_KIND.get(), SortColumn::Kind, true)).width(w_kind),
            container(header(last_label.get(), SortColumn::Git, !in_trash)).width(w_last),
        ];
        let headers = Row::new()
            .push(
                container(header(t::COLUMN_NAME.get(), SortColumn::Name, true)).width(Length::Fill),
            )
            .extend(
                columns
                    .into_iter()
                    .zip(shown)
                    .filter(|(_, on)| *on)
                    .map(|(c, _)| c.into()),
            )
            .spacing(metrics::LIST_COLUMN_GAP)
            .align_y(Alignment::Center);
        let headers: Element<'_, Message> = match self.view_mode {
            ViewMode::Icons => self.grid_header(),
            ViewMode::Columns => self.columns_header(),
            // The gallery names its item under it: nothing above, at the headers' height.
            ViewMode::Gallery => space().height(metrics::LIST_HEADER_HEIGHT).into(),
            _ => container(headers)
                .height(metrics::LIST_HEADER_HEIGHT)
                .padding([0.0, metrics::LIST_ROW_PADDING])
                .align_y(Alignment::Center)
                .into(),
        };

        // The content of a folder that opens rises a few pixels while fading in. With no
        // group opacity in iced, the fade is a veil of the window background laid on top,
        // which fades away.
        let reveal = self.content_fade.as_ref().map_or(1.0, |f| f.value(now));
        let content: Element<'_, Message> = if self.view_mode == ViewMode::Gallery {
            self.gallery_view()
        } else if self.view_mode == ViewMode::Columns {
            // The columns keep the folders above an empty one (lot E-13b).
            self.columns_view(now, (1.0 - reveal) * metrics::LIST_SLIDE)
        } else if self.entries.is_empty() {
            let empty = match (in_trash, self.search.is_empty()) {
                (_, false) => t::NO_MATCH,
                (true, true) => t::EMPTY_TRASH_VIEW,
                (false, true) => t::EMPTY_FOLDER,
            };
            container(ui::description(empty))
                .center(Length::Fill)
                .into()
        } else {
            let slide = (1.0 - reveal) * metrics::LIST_SLIDE;
            let content = match self.view_mode {
                ViewMode::Icons => self.tiles(slide),
                _ => self.rows(now, slide, shown),
            };
            scroll(content)
                .id(crate::app::LIST)
                .on_scroll(|v| Message::Scrolled(v.absolute_offset().y, v.bounds().height))
                .height(Length::Fill)
                .into()
        };
        // Files dragged over the folder shown, to drop there: it lights up (lot E-03).
        let lit = matches!(self.drop_light(), Some((None, _)));
        let content = container(content).width(Length::Fill).height(Length::Fill);
        let content = match lit {
            true => content.style(sherlock_ui::drag::target(1.0)),
            false => content,
        };
        let content = mouse_area(content)
            .on_press(Message::Blank)
            .on_right_press(Message::RightClick(None));
        let content: Element<'_, Message> = if reveal < 1.0 {
            stack![content, veil(color::palette().window, 1.0 - reveal)].into()
        } else {
            content.into()
        };
        column![headers, ui::divider(), content]
            .width(Length::Fill)
            .padding([0.0, metrics::LIST_PADDING])
            .into()
    }

    /// Only the visible rows, between two spacers that hold the place of the others: a
    /// listing of 5,000 files lays out only a few dozen widgets.
    fn rows(&self, now: Duration, slide: f32, shown: [bool; 4]) -> Element<'_, Message> {
        let row_height = metrics::LIST_ROW_HEIGHT;
        // Rows, the groups' headers counted (lot E-15b).
        let total = self.row_count();
        let (offset, _) = self.scroll;
        let visible = self.size.height;
        // Only the visible rows (plus a margin) are built, between two spacers that hold the
        // place of the others: a folder of 5,000 files puts a few dozen widgets in the tree.
        let first = ((offset - metrics::LIST_TOP_GAP) / row_height)
            .floor()
            .max(0.0) as usize;
        let first = first.saturating_sub(metrics::LIST_OVERSCAN).min(total);
        let last = ((offset + visible) / row_height).ceil() as usize + metrics::LIST_OVERSCAN;
        let last = last.min(total);
        let before = metrics::LIST_TOP_GAP + first as f32 * row_height + slide;
        let after = (total - last) as f32 * row_height;
        let rows = Column::new()
            .push(space().height(before))
            .extend((first..last).map(|r| match self.item_of_row(r) {
                Some(i) => self.row(i, &self.entries[i], shown),
                None => group_header(self.header_at(r).unwrap_or_default()),
            }))
            .push(space().height(after))
            .width(Length::Fill);
        // The selection is drawn under the rows, in the first layer of the stack, which sets
        // the stack size: it spans the whole list. Every other layer of a stack, and every
        // clipped container, costs the software renderer a full clip mask: the rows are one
        // layer, nothing in them clips, and the lasso adds one only while it is dragged.
        let dragging = self.lasso.as_ref().is_some_and(|l| l.dragging);
        if self.selection.is_empty() && !dragging {
            return rows.into();
        }
        let height = before + (total - first) as f32 * row_height;
        let mut layers = vec![
            self.selection_layer(now, first, last, slide, height),
            rows.into(),
        ];
        if let Some(lasso) = self.lasso.as_ref().filter(|l| l.dragging) {
            let (x, y, w, h) = lasso.rect();
            let rect = container(space())
                .width(w)
                .height(h)
                .style(sherlock_ui::evidence::lasso);
            let layer = column![
                space().height(y.max(0.0) + slide),
                row![space().width(x.max(0.0)), rect]
            ];
            layers.push(layer.into());
        }
        stack(layers).width(Length::Fill).into()
    }

    /// The selection under the rows. An item selected alone is a highlight that glides from
    /// row to row. Items that follow each other form one block, rounded at its two ends only,
    /// so that a run of selected rows reads as one piece (lot E-01). Only the blocks within the
    /// built rows are drawn; a block cut there ends among the rows built out of sight.
    fn selection_layer(
        &self,
        now: Duration,
        first: usize,
        last: usize,
        slide: f32,
        height: f32,
    ) -> Element<'_, Message> {
        let row_height = metrics::LIST_ROW_HEIGHT;
        let block = |h: f32| {
            container(space())
                .width(Length::Fill)
                .height(h)
                .style(theme::list_row(true))
        };
        let mut layer = Column::new().width(Length::Fill).height(height);
        match (&self.highlight, self.selection.single()) {
            (Some(highlight), Some(_)) => {
                let y = highlight.value(now) as f32 + slide;
                layer = layer
                    .push(space().height(y.max(0.0)))
                    .push(block(row_height));
            }
            _ => {
                // Runs of selected rows: a group's header splits a run (lot E-15b).
                let mut runs: Vec<(usize, usize)> = Vec::new();
                for row in self.selection.iter().map(|i| self.row_of(i)) {
                    match runs.last_mut() {
                        Some((_, end)) if *end == row => *end = row + 1,
                        _ => runs.push((row, row + 1)),
                    }
                }
                let mut y = 0.0;
                for (start, end) in runs {
                    let (start, end) = (start.max(first), end.min(last));
                    if start >= end {
                        continue;
                    }
                    let top = metrics::LIST_TOP_GAP + start as f32 * row_height + slide;
                    let size = (end - start) as f32 * row_height;
                    layer = layer.push(space().height(top - y)).push(block(size));
                    y = top + size;
                }
            }
        }
        layer.into()
    }

    fn row<'a>(&'a self, i: usize, entry: &'a Entry, shown: [bool; 4]) -> Element<'a, Message> {
        // The selection is drawn under the rows (`selection_layer`).
        let selected = self.selection.contains(i);
        let name: Element<'a, Message> = match &self.renaming {
            Some((path, value)) if *path == entry.path => {
                ui::text_field("", value, Some(Message::RenameInput))
                    .id(RENAME)
                    .on_submit(Message::RenameSubmit)
                    .into()
            }
            // Cut with « … » where the shaped text stops fitting (lot E-05).
            _ => ellipsis(crate::pathbar::visible(&entry.name))
                .font(typography::UI_MEDIUM)
                .width(Length::Fill)
                .into(),
        };
        // The triangle of a folder, turned down once unfolded, a step to the right for each
        // level (lot E-13d).
        let triangle: Element<'a, Message> = if entry.kind == Kind::Folder {
            let turn = if self.is_unfolded(&entry.path) {
                Icon::ChevronDown
            } else {
                Icon::Chevron
            };
            let glyph = ui::icon(turn, more::DISCLOSURE, color::palette().text_tertiary);
            mouse_area(container(glyph).center(more::DISCLOSURE))
                .on_press(Message::Disclose(entry.path.clone()))
                .interaction(iced::mouse::Interaction::Pointer)
                .into()
        } else {
            space().width(more::DISCLOSURE).into()
        };
        let indent = space().width(f32::from(entry.depth) * more::DISCLOSURE_INDENT);
        let name = row![
            indent,
            triangle,
            self.entry_picture(entry, metrics::LIST_ICON),
            name
        ]
        .push(self.tag_marks(entry))
        .spacing(metrics::GAP_ICON)
        .align_y(Alignment::Center)
        .width(Length::Fill);
        let [w_date, w_size, w_kind, w_last] = metrics::LIST_COLUMNS;
        let last: Element<'a, Message> = match (&entry.origin, entry.git) {
            (Some(origin), _) => ellipsis(self.origin_label(origin))
                .color(color::palette().text_secondary)
                .width(w_last)
                .into(),
            (None, Some(status)) => {
                let (label, tone) = git_badge(status);
                container(ui::badge(label, tone, selected))
                    .width(w_last)
                    .into()
            }
            (None, None) => space().width(w_last).into(),
        };
        let cells = [
            cell_ref(&entry.labels.date, w_date),
            cell_ref(&entry.labels.size, w_size),
            cell_ref(&entry.labels.kind, w_kind),
            last,
        ];
        let line = Row::new()
            .push(name)
            .extend(
                cells
                    .into_iter()
                    .zip(shown)
                    .filter(|(_, on)| *on)
                    .map(|(c, _)| c),
            )
            .spacing(metrics::LIST_COLUMN_GAP)
            .align_y(Alignment::Center);
        let line = container(line)
            .width(Length::Fill)
            .height(metrics::LIST_ROW_HEIGHT)
            .padding([0.0, metrics::LIST_ROW_PADDING])
            .align_y(Alignment::Center)
            .style(theme::list_row(false));
        // The folder a drop would land in lights up (lot E-03).
        let line = match self.drop_light() {
            Some((Some(target), light)) if target == i => container(line)
                .style(sherlock_ui::drag::target(light))
                .into(),
            _ => Element::from(line),
        };
        let line = hoverable(line, color::palette().hover, metrics::LIST_ROW_RADIUS).key(i as u64);
        mouse_area(line)
            .on_press(Message::Click(i))
            .on_right_press(Message::RightClick(Some(i)))
            .on_middle_press(Message::MiddleClick(i))
            .into()
    }

    fn preview_panel(&self, now: Duration) -> Element<'_, Message> {
        let content: Element<'_, Message> = match self.single() {
            None => container(ui::description(t::NOTHING_SELECTED))
                .center(Length::Fill)
                .into(),
            Some(entry) => {
                let in_trash = self.location == Location::Trash;
                let picture = if entry.kind == Kind::Folder || self.type_icon(entry).is_some() {
                    self.entry_picture(entry, metrics::PREVIEW_TILE_ICON)
                } else {
                    ui::icon(
                        entry.icon(),
                        metrics::PREVIEW_TILE_ICON,
                        theme::PREVIEW_TILE_ICON,
                    )
                    .into()
                };
                let tile = container(picture)
                    .center(metrics::PREVIEW_TILE)
                    .style(theme::preview_tile);
                let subtitle = match entry.git {
                    Some(status) => t::in_git(&entry.labels.size, git_badge(status).0),
                    None => entry.labels.size.clone(),
                };
                // Names are cut where the shaped text stops fitting, never clipped (lot E-05).
                let room = metrics::PREVIEW_WIDTH
                    - 2.0 * metrics::PREVIEW_PADDING
                    - metrics::PREVIEW_TILE
                    - metrics::PREVIEW_GAP;
                let title = column![
                    ellipsis(crate::pathbar::visible(&entry.name))
                        .font(typography::UI_SEMIBOLD)
                        .size(typography::CARD_TITLE_SIZE)
                        .width(room),
                    ellipsis(subtitle)
                        .color(color::palette().text_secondary)
                        .width(room),
                ];
                let header = row![tile, title]
                    .spacing(metrics::PREVIEW_GAP)
                    .align_y(Alignment::Center);
                // A name that hides what the file is: said before anything else (audit I-3).
                let header: Element<'_, Message> = match (self.disguise, entry.extension()) {
                    (Some(real), Some(extension)) => {
                        let real = match real {
                            Real::Program => t::REAL_PROGRAM,
                            Real::Png => t::REAL_PNG,
                            Real::Jpeg => t::REAL_JPEG,
                            Real::Gif => t::REAL_GIF,
                            Real::Pdf => t::REAL_PDF,
                            Real::Zip => t::REAL_ZIP,
                        };
                        let warning = ui::body(t::disguised(&visible(&extension), real.get()))
                            .font(typography::UI_SEMIBOLD)
                            .color(color::palette().salmon_text);
                        column![header, warning]
                            .spacing(metrics::PREVIEW_GAP)
                            .into()
                    }
                    _ => header.into(),
                };
                let body: Element<'_, Message> = match &self.preview {
                    Preview::Text(lines) => ui::code_block(lines).into(),
                    Preview::Image(handle) => image(handle.clone()).width(Length::Fill).into(),
                    Preview::Info => self.info(entry),
                };
                // The preview fades in: a veil of the panel background that fades away.
                let reveal = self.preview_fade.as_ref().map_or(1.0, |f| f.value(now));
                let body: Element<'_, Message> = if reveal < 1.0 {
                    stack![body, veil(color::palette().sidebar, 1.0 - reveal)].into()
                } else {
                    body
                };
                let action = if in_trash {
                    ui::primary_block(t::RESTORE.get(), Some(Message::Run(Command::Restore)))
                } else {
                    ui::primary_block(t::OPEN.get(), Some(Message::Run(Command::Open)))
                };
                let copy =
                    ui::secondary_block(t::COPY_PATH.get(), Some(Message::Run(Command::CopyPath)));
                let actions = column![action, copy].spacing(metrics::BUTTON_STACK_GAP);
                column![header, body, actions]
                    .spacing(metrics::PREVIEW_GAP)
                    .into()
            }
        };
        container(content)
            .width(metrics::PREVIEW_WIDTH)
            .height(Length::Fill)
            .padding(metrics::PREVIEW_PADDING)
            .style(theme::sidebar)
            .into()
    }

    /// Information of an item without a preview: date, kind, location.
    fn info<'a>(&self, entry: &'a Entry) -> Element<'a, Message> {
        let date = entry.modified.and_then(clock::local).map(texts::full_date);
        let date_label = match entry.origin {
            Some(_) => t::COLUMN_DELETED,
            None => t::COLUMN_MODIFIED,
        };
        let place = entry
            .origin
            .as_deref()
            .or(Some(entry.path.as_path()))
            .and_then(|p| p.parent())
            .map(|p| p.display().to_string());
        let lines = [
            (date_label, date),
            (t::COLUMN_KIND, Some(entry.labels.kind.clone())),
            (t::LOCATION, place),
        ];
        let lines = lines.into_iter().filter_map(|(label, value)| {
            let value = value?;
            Some(
                column![
                    ui::section_label(label.get()),
                    ui::body(value).color(color::palette().text_secondary)
                ]
                .into(),
            )
        });
        Column::with_children(lines)
            .spacing(metrics::PREVIEW_GAP)
            .into()
    }

    fn status_bar(&self) -> Element<'_, Message> {
        let (left, tint) = match &self.notice {
            Some(notice) if notice.error => (notice.text.clone(), color::palette().salmon_text),
            Some(notice) => (notice.text.clone(), color::palette().text_tertiary),
            None => (
                t::status(self.entries.len(), self.selection.len()),
                color::palette().text_tertiary,
            ),
        };
        let small = |content: String, tint| {
            ui::body(content)
                .size(typography::SMALL_SIZE)
                .color(tint)
                .wrapping(text::Wrapping::None)
        };
        // A copy or a move under way: its bar and its stop button (lot E-11).
        let right: Element<'_, Message> = match &self.progress {
            Some(progress) => {
                let fraction = progress.fraction();
                row![
                    small(
                        format!("{} %", (fraction * 100.0).round()),
                        color::palette().text_tertiary
                    ),
                    iced::widget::progress_bar(0.0..=1.0, fraction)
                        .length(metrics::SEARCH_WIDTH)
                        .girth(metrics::BORDER_WIDTH * 4.0),
                    ui::secondary_button(t::STOP.get(), Some(Message::StopTransfer)),
                ]
                .spacing(metrics::GAP_ICON)
                .align_y(Alignment::Center)
                .into()
            }
            None => small(t::HINT.into(), color::palette().text_tertiary).into(),
        };
        let line = row![small(left, tint), space::horizontal(), right].align_y(Alignment::Center);
        container(line)
            .width(Length::Fill)
            .height(metrics::STATUS_BAR_HEIGHT)
            .padding([0.0, metrics::STATUS_BAR_PADDING])
            .align_y(Alignment::Center)
            .into()
    }

    /// The menu and its submenu, unfolding or folding back from the menu's corner (lot E-01).
    /// `live`: open; a closing menu's entries send nothing.
    fn context_menu(
        &self,
        menu: &Menu,
        items: &[MenuItem],
        sub: &[MenuItem],
        live: bool,
    ) -> Element<'_, Message> {
        let mut layers: Vec<Element<'_, Message>> = vec![
            pin(self.menu_panel(menu, items))
                .x(menu.at.x)
                .y(menu.at.y)
                .into(),
        ];
        if menu.submenu.is_some() {
            let at = crate::menu::submenu_at(menu, items, sub, self.size);
            layers.push(pin(self.submenu_panel(menu, sub)).x(at.x).y(at.y).into());
        }
        let menu: Element<'_, Message> = stack(layers)
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
        if live {
            menu
        } else {
            menu.map(|_| Message::Inert)
        }
    }

    /// The tabs (lot D-27b), shown from two on, coming in and out with a fade and their
    /// height: each with its folder's name and a close button; a press shows it and starts
    /// dragging it, the middle button closes it.
    fn tab_bar(&self) -> Element<'_, Message> {
        let level = self.tab_bar_level();
        if level <= 0.0 {
            return space().height(0).into();
        }
        let tabs = self.tab_list();
        let mut bar = Row::new().spacing(metrics::GAP_TIGHT);
        for (i, location) in tabs.iter().enumerate() {
            let active = i == self.tabs.active;
            let name = crate::pathbar::visible(&self.name_of(location)).into_owned();
            let font = if active {
                typography::UI_SEMIBOLD
            } else {
                typography::UI
            };
            let close =
                ui::icon_button(Icon::Close, t::CLOSE_TAB.get(), Some(Message::CloseTab(i)));
            let line = row![
                sherlock_ui::ellipsis::ellipsis(name)
                    .font(font)
                    .width(Length::Fill),
                close
            ]
            .spacing(metrics::GAP_TIGHT)
            .align_y(Alignment::Center);
            let tab = container(line)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding([0.0, more::TAB_PADDING * 2.0])
                .align_y(Alignment::Center);
            let tab = if active { tab.style(theme::inset) } else { tab };
            let tab = hoverable(tab, color::palette().hover, metrics::CRUMB_RADIUS).key(i as u64);
            bar = bar.push(
                mouse_area(tab)
                    .on_press(Message::PressTab(i))
                    .on_enter(Message::OverTab(i))
                    .on_middle_press(Message::CloseTab(i)),
            );
        }
        let height = (more::TAB_BAR_HEIGHT * level).round();
        let bar = container(bar)
            .width(Length::Fill)
            .height(height)
            .padding([more::TAB_PADDING, metrics::TOOLBAR_PADDING])
            .clip(true);
        column![reveal(bar).opacity(level), ui::divider()].into()
    }

    /// The sheet that asks a server's name and password (lot E-07b), fading in.
    fn login_sheet<'a>(&'a self, login: &'a crate::app::Login) -> Element<'a, Message> {
        use crate::app::Field;
        let field = |placeholder: &str, value: &'a str, which: Field| {
            ui::text_field(placeholder, value, None)
                .on_input(move |text| Message::LoginInput(which, text))
                .on_submit(Message::LoginSubmit)
        };
        let remember = row![
            ui::toggle(login.remember, Some(Message::LoginRemember)),
            ui::description(t::LOGIN_REMEMBER),
        ]
        .spacing(metrics::GAP_ICON)
        .align_y(Alignment::Center);
        let card = column![
            ui::body(t::login_title(&login.server))
                .font(typography::UI_SEMIBOLD)
                .size(typography::CARD_TITLE_SIZE),
            ui::description(t::NETWORK_CREDENTIALS),
            field(t::LOGIN_USER.get(), &login.user, Field::User),
            field(t::LOGIN_DOMAIN.get(), &login.domain, Field::Domain),
            field(t::LOGIN_PASSWORD.get(), &login.password, Field::Password).secure(true),
            remember,
            row![
                space::horizontal(),
                ui::secondary_button(t::CANCEL.get(), Some(Message::LoginCancel)),
                ui::primary_button(t::LOGIN_CONNECT.get(), Some(Message::LoginSubmit)),
            ]
            .spacing(metrics::BUTTON_STACK_GAP),
        ]
        .spacing(metrics::PREVIEW_GAP);
        let panel = ui::floating_panel(card, metrics::DIALOG_WIDTH);
        let level = self
            .login_fade
            .as_ref()
            .map_or(1.0, |f| f.value(self.now()));
        let panel = reveal(panel)
            .opacity(level)
            .offset(0.0, (1.0 - level) * metrics::LIST_SLIDE);
        opaque(container(panel).center(Length::Fill).style(theme::scrim))
    }

    /// The large preview of Space, after the Finder's Quick Look (lot E-12): the item's name,
    /// its content as large as the window allows, on glass, zooming in and out.
    fn quick_look_layer(&self) -> Option<Element<'_, Message>> {
        let level = self.look_level();
        if level <= 0.0 {
            return None;
        }
        let entry = self.single()?;
        let width = (self.size.width * more::QUICK_LOOK_SHARE).round();
        let height = (self.size.height * more::QUICK_LOOK_SHARE).round();
        let body: Element<'_, Message> = match &self.preview {
            Preview::Text(lines) => scroll(ui::code_block(lines)).height(Length::Fill).into(),
            Preview::Image(handle) => container(
                image(handle.clone())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(iced::ContentFit::Contain),
            )
            .center(Length::Fill)
            .into(),
            Preview::Info => self.info(entry),
        };
        let card = column![
            ui::body(
                elide(
                    &crate::pathbar::visible(&entry.name),
                    (width / typography::UI_CHAR_WIDTH) as usize
                )
                .into_owned()
            )
            .font(typography::UI_SEMIBOLD)
            .size(typography::CARD_TITLE_SIZE)
            .wrapping(text::Wrapping::None),
            container(body).height(Length::Fill),
        ]
        .spacing(metrics::PREVIEW_GAP)
        .height(height - 2.0 * metrics::PANEL_PADDING);
        let panel = ui::floating_panel(card, width);
        let scale = more::QUICK_LOOK_FROM + (1.0 - more::QUICK_LOOK_FROM) * level;
        let panel = reveal(panel).opacity(level).scale(scale, (0.5, 0.5));
        let panel = if self.looking {
            Element::from(panel)
        } else {
            Element::from(panel).map(|_| Message::Inert)
        };
        // The window dims behind it, with it; a click outside closes it.
        let scrim = container(space())
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::scrim);
        let catcher =
            mouse_area(reveal(scrim).opacity(level)).on_press(Message::Run(Command::QuickLook));
        Some(stack![opaque(catcher), container(panel).center(Length::Fill)].into())
    }

    /// The names a paste would take: replace, keep both, skip, for all of them (lot E-11).
    fn taken_dialog(&self, names: &[String]) -> Element<'_, Message> {
        use crate::transfer_job::Taken;
        let first = names.first().map(String::as_str).unwrap_or_default();
        let actions = row![
            ui::secondary_button(t::CANCEL.get(), Some(Message::TakenChoice(None))),
            space::horizontal(),
            ui::secondary_button(t::SKIP.get(), Some(Message::TakenChoice(Some(Taken::Skip)))),
            ui::secondary_button(
                t::KEEP_BOTH.get(),
                Some(Message::TakenChoice(Some(Taken::KeepBoth)))
            ),
            ui::primary_button(
                t::REPLACE.get(),
                Some(Message::TakenChoice(Some(Taken::Replace)))
            ),
        ]
        .spacing(metrics::BUTTON_STACK_GAP);
        let card = column![
            ui::body(t::taken_question(
                names.len(),
                &crate::pathbar::visible(first)
            ))
            .font(typography::UI_SEMIBOLD)
            .size(typography::CARD_TITLE_SIZE),
            ui::description(t::TAKEN_DETAIL),
            actions,
        ]
        .spacing(metrics::PREVIEW_GAP);
        let panel = ui::floating_panel(card, metrics::DIALOG_WIDTH * 1.4);
        opaque(container(panel).center(Length::Fill).style(theme::scrim))
    }

    /// The menu itself, unfolding or folding back from its top left corner (lot E-01).
    pub(crate) fn menu_panel<'a>(
        &'a self,
        menu: &Menu,
        items: &[MenuItem],
    ) -> Element<'a, Message> {
        let now = self.now();
        let (opacity, scale) = (self.menu_motion.opacity(now), self.menu_motion.scale(now));
        // Colors taken while the menu is built fade with it too.
        color::with_opacity(opacity, || {
            let entries = items.iter().enumerate().map(|(i, item)| {
                let lit = menu.submenu.is_none() && menu.highlight == Some(i);
                self.menu_entry(*item, lit, menu.submenu, true)
            });
            let main = ui::floating_menu(entries, metrics::CONTEXT_MENU_WIDTH);
            reveal(main)
                .opacity(opacity)
                .scale(scale, (0.0, 0.0))
                .into()
        })
    }

    /// The open submenu, with the same motion as its menu.
    pub(crate) fn submenu_panel<'a>(
        &'a self,
        menu: &Menu,
        sub: &[MenuItem],
    ) -> Element<'a, Message> {
        let now = self.now();
        let (opacity, scale) = (self.menu_motion.opacity(now), self.menu_motion.scale(now));
        color::with_opacity(opacity, || {
            let entries = sub
                .iter()
                .enumerate()
                .map(|(i, item)| self.menu_entry(*item, menu.highlight == Some(i), None, false));
            let width = crate::menu::submenu_width(menu.submenu);
            let panel = ui::floating_menu(entries, width);
            reveal(panel)
                .opacity(opacity)
                .scale(scale, (0.0, 0.0))
                .into()
        })
    }

    fn dialog(&self) -> Element<'_, Message> {
        let actions = row![
            space::horizontal(),
            ui::secondary_button(t::CANCEL.get(), Some(Message::CancelEmpty)),
            ui::danger_button(t::CONFIRM_EMPTY.get(), Some(Message::ConfirmEmpty)),
        ]
        .spacing(metrics::BUTTON_STACK_GAP);
        let card = column![
            ui::body(t::EMPTY_TRASH_QUESTION)
                .font(typography::UI_SEMIBOLD)
                .size(typography::CARD_TITLE_SIZE),
            ui::description(t::empty_trash_detail(self.empty_ids_len())),
            actions,
        ]
        .spacing(metrics::PREVIEW_GAP);
        let panel = ui::floating_panel(card, metrics::DIALOG_WIDTH);
        opaque(container(panel).center(Length::Fill).style(theme::scrim))
    }
}

impl App {
    /// An application's icon at the size of a menu icon, whatever its own size; an empty
    /// square of that size when it has none, so that every name starts at the same place.
    fn app_icon(&self, id: &str) -> Option<Element<'_, Message>> {
        let size = metrics::ICON_SIZE;
        Some(match self.icons.get(id) {
            Some(AppIcon::Raster(handle)) => image(handle.clone()).width(size).height(size).into(),
            // Smooth edges on the GPU (UI-05).
            Some(AppIcon::Vector(handle)) => sherlock_ui::raster::icon(handle, size).into(),
            None => space().width(size).height(size).into(),
        })
    }

    /// The chooser of every application: a search, the list, and the "always" switch.
    fn chooser(&self, search: &str) -> Element<'_, Message> {
        let needle = search.to_lowercase();
        let apps: Vec<_> = self
            .catalog
            .as_ref()
            .map(|c| c.choosable())
            .unwrap_or_default()
            .into_iter()
            .filter(|app| needle.is_empty() || app.name.to_lowercase().contains(&needle))
            .collect();
        let list: Element<'_, Message> = if apps.is_empty() {
            container(ui::description(t::CHOOSER_EMPTY))
                .center_x(Length::Fill)
                .height(self.chooser_list_height())
                .into()
        } else {
            let rows = apps.into_iter().map(|app| {
                ui::menu_item_with(
                    self.app_icon(&app.id),
                    app.name.as_str(),
                    Trailing::None,
                    Some(Message::OpenWithApp(app.id.clone())),
                )
                .into()
            });
            // Rows keep their height (and long names their single line, with « … »): a list
            // longer than its room scrolls.
            scroll(Column::with_children(rows))
                .height(self.chooser_list_height())
                .into()
        };
        let always = row![
            ui::toggle(self.always, Some(Message::Always)),
            ui::description(t::ALWAYS),
        ]
        .spacing(metrics::GAP_ICON)
        .align_y(Alignment::Center);
        let card = column![
            ui::body(t::CHOOSER_TITLE)
                .font(typography::UI_SEMIBOLD)
                .size(typography::CARD_TITLE_SIZE),
            ui::search_field(
                t::CHOOSER_SEARCH.get(),
                search,
                Some(Message::ChooserSearch),
                crate::app::CHOOSER_SEARCH,
                metrics::DIALOG_WIDTH,
            ),
            list,
            always,
            row![
                space::horizontal(),
                ui::secondary_button(t::CANCEL.get(), Some(Message::CloseChooser))
            ],
        ]
        .spacing(metrics::PREVIEW_GAP);
        let panel = ui::floating_panel(card, metrics::DIALOG_WIDTH + 2.0 * metrics::PANEL_PADDING);
        opaque(container(panel).center(Length::Fill).style(theme::scrim))
    }

    /// The tags' row of the menu (lot E-18): a dot per colour, ringed when every selected item
    /// has its tag; a press gives the tag, or takes it away.
    fn tags_row<'a>(&self, row: crate::app::TagRow) -> Element<'a, Message> {
        use crate::app::TagRow;
        let p = color::palette();
        let dots = sherlock_ui::evidence::TAG_COLORS
            .iter()
            .enumerate()
            .map(|(i, dot)| {
                let on = match row {
                    TagRow::Give => self.selection_tagged(i),
                    TagRow::Filter => self.filters.tags.contains(&self.tag_names.0[i]),
                };
                let command = match row {
                    TagRow::Give => Command::ToggleTag(i),
                    TagRow::Filter => Command::FilterTag(i),
                };
                let ring = if on { p.text_primary } else { p.menu_glass };
                let dot = ui::tag_dots(&[*dot], more::TAG_DOT_MENU, ring);
                iced::widget::button(dot)
                    .padding(0)
                    .style(iced::widget::button::text)
                    .on_press(Message::Run(command))
                    .into()
            });
        container(
            Row::with_children(dots)
                .spacing(more::TAG_MENU_GAP)
                .align_y(Alignment::Center),
        )
        .height(metrics::MENU_ITEM_HEIGHT)
        .padding([0.0, metrics::MENU_ITEM_PADDING])
        .align_y(Alignment::Center)
        .into()
    }

    /// An entry of the menu or submenu. `lit`: highlighted from the keyboard. Hovering an
    /// entry of the main menu opens or closes the submenu, as in any menu.
    fn menu_entry<'a>(
        &'a self,
        item: MenuItem,
        lit: bool,
        submenu_open: Option<Sub>,
        main: bool,
    ) -> Element<'a, Message> {
        let light = |control: ui::Control<'a, Message>| {
            if lit {
                control.status(button::Status::Hovered)
            } else {
                control
            }
        };
        match item {
            MenuItem::Separator => ui::menu_separator(),
            MenuItem::Disabled(label) => ui::menu_item(label, Trailing::None, None).into(),
            MenuItem::Tags(row) => self.tags_row(row),
            MenuItem::App(index) => {
                let Some(app) = self.open_with.get(index) else {
                    return space().into();
                };
                // The first one is the default for the type.
                let trailing = if index == 0 {
                    Trailing::Checked
                } else {
                    Trailing::None
                };
                let icon = self.app_icon(&app.id);
                let control = ui::menu_item_with(
                    icon,
                    app.name.as_str(),
                    trailing,
                    Some(Message::OpenWithApp(app.id.clone())),
                );
                light(control).into()
            }
            MenuItem::Submenu(sub) => {
                let label = match sub {
                    Sub::OpenWith => t::OPEN_WITH,
                    Sub::AskSherlock => t::ASK_SHERLOCK,
                    Sub::SortBy => more::SORT_BY,
                    Sub::View => more::VIEW,
                    Sub::GroupBy => t::GROUP_BY,
                };
                let open = submenu_open == Some(sub);
                let toggle = Message::Submenu((!open).then_some(sub));
                let mut control = ui::menu_item(label.get(), Trailing::Submenu, Some(toggle));
                if open {
                    control = ui::open(control);
                }
                mouse_area(light(control))
                    .on_enter(Message::Submenu(Some(sub)))
                    .into()
            }
            MenuItem::Action {
                label,
                keys,
                command,
                danger,
                checked,
            } => {
                let trailing = match (checked, keys) {
                    (true, _) => Trailing::Checked,
                    (false, Some(keys)) => Trailing::Shortcut(keys),
                    (false, None) => Trailing::None,
                };
                let mut control = ui::menu_item(label, trailing, Some(Message::Run(command)));
                if danger {
                    control = ui::danger(control);
                }
                let control = light(control);
                if main && submenu_open.is_some() {
                    mouse_area(control).on_enter(Message::Submenu(None)).into()
                } else {
                    control.into()
                }
            }
        }
    }
}
