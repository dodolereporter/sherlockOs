//! The window: the title bar, the tabs as on the Terminal board, the panes of the active tab,
//! the search bar over them, Sherlock's panel on the right, and the right-click menu.

use iced::widget::{
    Column, Row, button, column, container, mouse_area, pane_grid, pin, row, space, stack, svg,
    text,
};
use iced::{Alignment, Element, Length, Padding};
use sherlock_ui::app_icon::AppIcon;
use sherlock_ui::component::{self as ui, Trailing};
use sherlock_ui::i18n::Tr;
use sherlock_ui::icon::Icon;
use sherlock_ui::terminal::{self as look, text as t};
use sherlock_ui::{color, metrics, theme, typography};

use crate::app::{App, Menu, MenuAction, Message, SEARCH_FIELD, WindowAction};
use crate::grid::{self, Highlights};
use crate::input::Action;

impl App {
    /// The window of the Wayland daemon: there is only one.
    pub fn view_window(&self, _window: iced::window::Id) -> iced::Element<'_, Message> {
        self.view()
    }

    pub fn view(&self) -> Element<'_, Message> {
        let highlights = self.highlights();
        let mut body = Row::new().height(Length::Fill);
        body = body.push(self.panes(highlights));
        if self.panel.is_some() {
            body = body.push(self.panel());
        }
        let mut window = Column::new().push(self.title_bar());
        if self.tabs.len() > 1 {
            window = window.push(self.tab_bar());
        }
        window = window.push(body);
        let window = container(window)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::window);
        let mut layers: Vec<Element<'_, Message>> = vec![window.into()];
        if let Some(menu) = &self.menu {
            layers.push(self.menu_layer(menu));
        }
        stack(layers).into()
    }

    fn title_bar(&self) -> Element<'_, Message> {
        let icon = AppIcon::Inquiry.at(metrics::APP_BADGE, 1.0);
        let badge = svg(svg::Handle::from_memory(icon.as_bytes()))
            .width(metrics::APP_BADGE)
            .height(metrics::APP_BADGE);
        let label = self
            .focused()
            .and_then(crate::pane::Pane::label)
            .unwrap_or_default();
        let controls = ui::window_controls(
            [t::MINIMIZE.get(), t::MAXIMIZE.get(), t::CLOSE.get()],
            [
                Message::Window(WindowAction::Minimize),
                Message::Window(WindowAction::Maximize),
                Message::Window(WindowAction::Close),
            ],
        );
        let explain =
            ui::secondary_button(t::EXPLAIN.get(), Some(Message::Action(Action::Explain)));
        let mut line = row![
            badge,
            ui::body(t::APP_NAME.get()).font(typography::UI_SEMIBOLD),
            ui::ellipsis(label).color(color::palette().text_tertiary),
            space::horizontal(),
        ]
        .spacing(metrics::GAP_ICON)
        .align_y(Alignment::Center);
        if let Some(notice) = &self.notice {
            line = line.push(ui::description(notice.clone()));
        }
        let line = line
            .push(explain)
            .push(ui::icon_button(
                Icon::Search,
                t::SEARCH.get(),
                Some(Message::Action(Action::Search)),
            ))
            .push(controls);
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

    /// The tabs, from two on: each with its name and its close button, the active one
    /// underlined in green with its dot; « + » at the end.
    fn tab_bar(&self) -> Element<'_, Message> {
        let mut tabs = Row::new().spacing(metrics::GAP_TIGHT).height(Length::Fill);
        for (index, tab) in self.tabs.iter().enumerate() {
            let active = index == self.active;
            let label = tab
                .panes
                .get(tab.focus)
                .and_then(|id| self.panes.get(id))
                .and_then(crate::pane::Pane::label)
                .unwrap_or_else(|| look::tab_number(index + 1));
            let mut name = Row::new()
                .spacing(metrics::GAP_INLINE / 2.0)
                .align_y(Alignment::Center);
            if active {
                name = name.push(
                    container(space())
                        .width(look::TAB_DOT)
                        .height(look::TAB_DOT)
                        .style(|_| container::Style {
                            background: Some(iced::Background::Color(
                                color::palette().accent.into(),
                            )),
                            border: iced::border::rounded(look::TAB_DOT / 2.0),
                            ..container::Style::default()
                        }),
                );
            }
            let font = if active {
                typography::UI_SEMIBOLD
            } else {
                typography::UI
            };
            name = name
                .push(ui::ellipsis(label).font(font))
                .push(ui::icon_button(
                    Icon::Close,
                    t::CLOSE_TAB.get(),
                    Some(Message::CloseTab(index)),
                ));
            let tab_button = button(container(name).center_y(Length::Fill))
                .padding([0.0, look::TAB_PADDING])
                .height(Length::Fill)
                .on_press(Message::SelectTab(index))
                .style(look::tab(active));
            let line = container(space())
                .width(Length::Fill)
                .height(look::TAB_LINE);
            let line = if active {
                line.style(look::tab_line)
            } else {
                line
            };
            tabs = tabs.push(
                column![tab_button, line]
                    .width(Length::Shrink)
                    .max_width(look::TAB_MAX_WIDTH),
            );
        }
        let new = button(text(look::NEW_TAB_MARK).size(typography::CARD_TITLE_SIZE))
            .on_press(Message::Action(Action::NewTab))
            .padding([0.0, metrics::GAP_ICON])
            .style(look::tab(false));
        let tabs = tabs.push(container(new).center_y(Length::Fill));
        container(tabs)
            .width(Length::Fill)
            .height(look::TAB_BAR_HEIGHT)
            .padding([0.0, metrics::GAP_ICON])
            .style(look::tab_bar)
            .into()
    }

    /// The panes of the active tab, the search bar over the one with the keyboard.
    fn panes(&self, highlights: Option<Highlights>) -> Element<'_, Message> {
        let Some(tab) = self.tabs.get(self.active) else {
            return container(space())
                .width(Length::Fill)
                .height(Length::Fill)
                .style(look::screen)
                .into();
        };
        let several = tab.panes.len() > 1;
        let grid = pane_grid(&tab.panes, move |grid_pane, id, _| {
            let focused = grid_pane == tab.focus;
            let content: Element<'_, Message> = match self.panes.get(id) {
                Some(pane) => {
                    let lights = if focused { highlights.clone() } else { None };
                    grid::grid(pane, focused, self.font_size, lights).into()
                }
                None => space().into(),
            };
            let style = look::pane(focused && several);
            pane_grid::Content::new(container(content).style(style))
        })
        .spacing(look::PANE_GAP)
        .on_resize(metrics::GAP_ICON, Message::Resized);
        let mut layers: Vec<Element<'_, Message>> = vec![
            container(grid)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(look::screen)
                .into(),
        ];
        if let Some(search) = &self.search {
            layers.push(
                container(self.search_bar(search))
                    .align_right(Length::Fill)
                    .padding(metrics::GAP_ICON)
                    .into(),
            );
        }
        stack(layers)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn search_bar(&self, search: &crate::app::Search) -> Element<'_, Message> {
        let count = if search.query.is_empty() {
            String::new()
        } else if search.count == 0 {
            t::NO_MATCH.get().to_owned()
        } else {
            look::matches(search.count)
        };
        let field = ui::text_field(
            t::SEARCH_FIELD.get(),
            &search.query,
            Some(Message::SearchInput),
        )
        .id(SEARCH_FIELD)
        .on_submit(Message::SearchNext(false))
        .width(Length::Fill);
        let line = row![
            field,
            ui::description(count),
            ui::icon_button(
                Icon::SortUp,
                t::PREVIOUS.get(),
                Some(Message::SearchNext(false))
            ),
            ui::icon_button(
                Icon::SortDown,
                t::NEXT.get(),
                Some(Message::SearchNext(true))
            ),
            ui::icon_button(Icon::Close, t::CLOSE.get(), Some(Message::CloseSearch)),
        ]
        .spacing(metrics::GAP_TIGHT)
        .align_y(Alignment::Center);
        container(line)
            .width(look::SEARCH_WIDTH)
            .height(look::SEARCH_HEIGHT)
            .padding([0.0, metrics::GAP_ICON])
            .center_y(look::SEARCH_HEIGHT)
            .style(theme::menu)
            .into()
    }

    /// Sherlock's panel: what it reads, then his answer as his application shows it.
    fn panel(&self) -> Element<'_, Message> {
        let Some(panel) = &self.panel else {
            return space().into();
        };
        let head = row![
            ui::section_label(t::PANEL_TITLE.get()),
            space::horizontal(),
            ui::icon_button(Icon::Close, t::PANEL_CLOSE.get(), Some(Message::ClosePanel)),
        ]
        .align_y(Alignment::Center);
        let thread =
            sherlock_app::view::thread(&panel.thread, std::time::Duration::ZERO).map(|message| {
                match message {
                    sherlock_app::app::Message::Link(url) => Message::OpenLink(url),
                    sherlock_app::app::Message::Copy(text) => Message::CopyText(text),
                    _ => Message::Nothing,
                }
            });
        let open = panel.id.as_ref().map(|_| Message::OpenInSherlock);
        let body = column![
            head,
            ui::description(t::PANEL_LINE.get()),
            sherlock_ui::scroll::scroll(thread)
                .anchor_bottom()
                .height(Length::Fill),
            ui::secondary_button(t::PANEL_OPEN.get(), open),
        ]
        .spacing(metrics::GAP_ICON);
        container(body)
            .width(look::PANEL_WIDTH)
            .height(Length::Fill)
            .padding(look::PANEL_PADDING)
            .style(look::panel)
            .into()
    }

    /// The right-click menu where it was asked, over a veil that closes it.
    fn menu_layer(&self, menu: &Menu) -> Element<'_, Message> {
        let item =
            |label: &'static str, keys: Option<Tr>, action: MenuAction| -> Element<'_, Message> {
                let trailing = keys.map_or(Trailing::None, |keys| Trailing::Shortcut(keys.get()));
                ui::menu_item(label, trailing, Some(Message::Menu(action))).into()
            };
        let mut entries: Vec<Element<'_, Message>> = Vec::new();
        if let Some(link) = &menu.link {
            entries.push(item(
                t::OPEN_LINK.get(),
                None,
                MenuAction::OpenLink(link.clone()),
            ));
            entries.push(item(
                t::COPY_LINK.get(),
                None,
                MenuAction::CopyLink(link.clone()),
            ));
            entries.push(ui::menu_separator());
        }
        entries.extend([
            item(t::COPY.get(), Some(look::keys::COPY), MenuAction::Copy),
            item(t::PASTE.get(), Some(look::keys::PASTE), MenuAction::Paste),
            item(
                t::SELECT_ALL.get(),
                Some(look::keys::SELECT_ALL),
                MenuAction::SelectAll,
            ),
            ui::menu_separator(),
            item(
                t::SPLIT_RIGHT.get(),
                Some(look::keys::SPLIT_RIGHT),
                MenuAction::SplitRight,
            ),
            item(
                t::SPLIT_DOWN.get(),
                Some(look::keys::SPLIT_DOWN),
                MenuAction::SplitDown,
            ),
            item(
                t::SEARCH.get(),
                Some(look::keys::SEARCH),
                MenuAction::Search,
            ),
            ui::menu_separator(),
            item(
                t::EXPLAIN.get(),
                Some(look::keys::EXPLAIN),
                MenuAction::Explain,
            ),
            ui::menu_separator(),
            item(
                t::CLOSE_PANE.get(),
                Some(look::keys::CLOSE_PANE),
                MenuAction::ClosePane,
            ),
        ]);
        let menu_panel = ui::floating_menu(entries, look::MENU_WIDTH);
        let veil = mouse_area(container(space()).width(Length::Fill).height(Length::Fill))
            .on_press(Message::CloseMenu)
            .on_right_press(Message::CloseMenu);
        // Inside the window, whatever the corner it was asked in.
        let items = entries_count(menu);
        let height = 2.0 * metrics::MENU_PADDING
            + items.0 as f32 * metrics::MENU_ITEM_HEIGHT
            + items.1 as f32 * (2.0 * metrics::MENU_SEPARATOR_MARGIN.0 + metrics::BORDER_WIDTH);
        let x = menu
            .at
            .x
            .min(self.size.width - look::MENU_WIDTH - metrics::MENU_PADDING)
            .max(0.0);
        let y = menu
            .at
            .y
            .min(self.size.height - height - metrics::MENU_PADDING)
            .max(0.0);
        stack![veil, pin(menu_panel).x(x).y(y)]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

/// The entries and the separators of the menu.
fn entries_count(menu: &Menu) -> (usize, usize) {
    if menu.link.is_some() { (10, 4) } else { (8, 3) }
}
