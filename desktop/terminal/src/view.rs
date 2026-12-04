//! The window as the Terminal board draws it: the title bar, the tabs named by their project,
//! the panes, the project's sidebar on the right (recipes and containers), the bar of hints at
//! the bottom. A pane whose shell marks its commands shows them as blocks, its prompt in a
//! card at the bottom with the folder, the branch, the toolchain and the containers; a shell
//! without marks, or a program on the other screen (vim, htop), shows the classic grid.

use iced::widget::{
    Column, Row, Space, button, column, container, mouse_area, pane_grid, pin, responsive, row,
    space, stack, svg, text,
};
use iced::{Alignment, Element, Length, Padding};
use sherlock_ui::component::{self as ui, Trailing};
use sherlock_ui::i18n::Tr;
use sherlock_ui::icon::Icon;
use sherlock_ui::terminal::{self as look, Pill, text as t};
use sherlock_ui::{color, metrics, theme, typography};

use crate::app::{
    App, BlockAction, Entry, Menu, MenuAction, Message, PALETTE_FIELD, PaletteMode, SEARCH_FIELD,
    WindowAction,
};
use crate::blocks::Block;
use crate::grid::{self, Highlights};
use crate::help::Help;
use crate::input::Action;
use crate::pane::{GridSize, Inside, Pane};
use crate::project::{ServiceState, Toolchain};

/// An icon of the board's own paths (`look::FLASK`, `look::PLUS`).
fn path_icon<'a>(path: &str, size: f32, stroke: f32, tint: color::Color) -> Element<'a, Message> {
    svg(svg::Handle::from_memory(
        look::icon_svg(path, stroke).into_bytes(),
    ))
    .width(size)
    .height(size)
    .style(move |_, _| svg::Style {
        color: Some(tint.into()),
    })
    .into()
}

/// A small text of the interface.
fn small<'a>(content: impl text::IntoFragment<'a>, tint: color::Color) -> text::Text<'a> {
    text(content)
        .font(typography::UI)
        .size(typography::SMALL_SIZE)
        .color(tint)
}

/// A segment: its icon, its text in JetBrains Mono medium.
fn pill<'a>(kind: Pill, icon: Option<Icon>, label: String) -> Element<'a, Message> {
    let (_, ink) = kind.colors();
    let mut line = Row::new()
        .spacing(look::PILL_GAP)
        .align_y(Alignment::Center);
    if let Some(icon) = icon {
        line = line.push(ui::icon(icon, look::PILL_ICON, ink));
    }
    line = line.push(
        text(label)
            .font(typography::CODE_MEDIUM)
            .size(look::PILL_TEXT)
            .color(ink)
            .wrapping(text::Wrapping::None),
    );
    container(line)
        .height(look::PILL_HEIGHT)
        .padding([0.0, look::PILL_PADDING])
        .center_y(look::PILL_HEIGHT)
        .style(look::pill(kind))
        .into()
}

/// A block's small button: « Copier », « Relancer », the fold's.
fn small_button<'a>(label: String, height: f32, message: Message) -> Element<'a, Message> {
    button(container(small(label, color::palette().text_secondary)).center_y(Length::Fill))
        .height(height)
        .padding([0.0, look::BLOCK_BUTTON_PADDING])
        .on_press(message)
        .style(look::small_button)
        .into()
}

/// The name of a folder in a block's header: its last part, `~` for home.
fn folder_name(path: &std::path::Path) -> String {
    let tilde = crate::context::tilde(path);
    if tilde == "~" {
        return tilde;
    }
    path.file_name()
        .map_or(tilde, |n| n.to_string_lossy().into_owned())
}

fn toolchain_label(toolchain: &Toolchain) -> String {
    let (name, version) = match toolchain {
        Toolchain::Rust { channel } => ("Rust", channel.as_deref()),
        Toolchain::Node { version } => ("Node", version.as_deref()),
        Toolchain::Java => ("Java", None),
        Toolchain::Kotlin => ("Kotlin", None),
        Toolchain::Go { version } => ("Go", version.as_deref()),
        Toolchain::Python => ("Python", None),
        Toolchain::Php => ("PHP", None),
        Toolchain::Ruby => ("Ruby", None),
        Toolchain::Dotnet => (".NET", None),
    };
    look::toolchain(name, version)
}

impl App {
    /// The window of the Wayland daemon: there is only one.
    pub fn view_window(&self, _window: iced::window::Id) -> iced::Element<'_, Message> {
        self.view()
    }

    pub fn view(&self) -> Element<'_, Message> {
        let highlights = self.highlights();
        let mut body = Row::new().height(Length::Fill);
        body = body.push(self.panes(highlights));
        if self.sidebar_shown() {
            body = body.push(rule_vertical()).push(self.sidebar());
        }
        if self.panel.as_ref().is_some_and(|p| !p.fix) {
            body = body.push(self.panel());
        }
        let window = column![
            self.title_bar(),
            self.tab_bar(),
            rule(),
            body,
            rule(),
            self.hint_bar(),
        ];
        let window = container(window)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::window);
        let mut layers: Vec<Element<'_, Message>> = vec![window.into()];
        if self.palette.is_some() {
            layers.push(self.palette_layer());
        }
        if let Some(menu) = &self.menu {
            layers.push(self.menu_layer(menu));
        }
        stack(layers).into()
    }

    /// The board's title bar: the square of the application, its name, the project; the
    /// sidebar's switch, the search, the window's buttons.
    fn title_bar(&self) -> Element<'_, Message> {
        let p = color::palette();
        let icon = sherlock_ui::app_icon::AppIcon::Inquiry.at(look::TITLE_BADGE, 1.0);
        let badge = svg(svg::Handle::from_memory(icon.as_bytes()))
            .width(look::TITLE_BADGE)
            .height(look::TITLE_BADGE);
        let label = self
            .focused()
            .map(|pane| self.pane_name(pane))
            .unwrap_or_default();
        let controls = ui::window_controls(
            [t::MINIMIZE.get(), t::MAXIMIZE.get(), t::CLOSE.get()],
            [
                Message::Window(WindowAction::Minimize),
                Message::Window(WindowAction::Maximize),
                Message::Window(WindowAction::Close),
            ],
        );
        let mut line = row![
            badge,
            ui::body(t::APP_NAME.get()).font(typography::UI_SEMIBOLD),
            ui::ellipsis(label).color(p.text_tertiary),
            space::horizontal(),
        ]
        .spacing(metrics::GAP_ICON)
        .align_y(Alignment::Center);
        if let Some(notice) = &self.notice {
            line = line.push(ui::description(notice.clone()));
        }
        let line = line
            .push(ui::icon_button(
                Icon::Search,
                t::SEARCH.get(),
                Some(Message::Action(Action::Search)),
            ))
            .push(ui::icon_button(
                Icon::Sidebar,
                t::SIDEBAR.get(),
                Some(Message::Action(Action::ToggleSidebar)),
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

    /// What a pane is called: the container it opened in, its project, else its title.
    pub fn pane_name(&self, pane: &Pane) -> String {
        match &pane.inside {
            Some(Inside::Container(name)) => return look::container_tab(name),
            Some(Inside::Sandbox(name)) => return look::sandbox_tab(name),
            None => {}
        }
        if pane.session.integrated
            && let Some(project) = pane.context.project()
        {
            return project;
        }
        pane.label().unwrap_or_default()
    }

    /// The tabs: the active one underlined in green with its dot, a flask for a sandbox or a
    /// container; « + » at the end.
    fn tab_bar(&self) -> Element<'_, Message> {
        let p = color::palette();
        let mut tabs = Row::new().spacing(metrics::GAP_TIGHT).height(Length::Fill);
        for (index, tab) in self.tabs.iter().enumerate() {
            let active = index == self.active;
            let pane = tab.panes.get(tab.focus).and_then(|id| self.panes.get(id));
            let label = pane
                .map(|pane| self.pane_name(pane))
                .filter(|l| !l.is_empty())
                .unwrap_or_else(|| look::tab_number(index + 1));
            let mut name = Row::new()
                .spacing(metrics::GAP_ICON)
                .align_y(Alignment::Center);
            if active {
                name = name.push(
                    container(space())
                        .width(look::TAB_DOT)
                        .height(look::TAB_DOT)
                        .style(look::dot(p.accent)),
                );
            }
            if pane.is_some_and(|pane| pane.inside.is_some()) {
                name = name.push(path_icon(
                    look::FLASK,
                    14.0,
                    metrics::ICON_STROKE,
                    p.amber_text,
                ));
            }
            let font = if active {
                typography::UI_SEMIBOLD
            } else {
                typography::UI
            };
            name = name.push(ui::ellipsis(label).font(font));
            // As on the board, no cross: a middle click or Ctrl + Shift + W closes a tab.
            let tab_button = button(container(name).center_y(Length::Fill))
                .padding([0.0, look::TAB_PADDING])
                .height(Length::Fill)
                .on_press(Message::SelectTab(index))
                .style(look::tab(active));
            let tab_button = mouse_area(tab_button).on_middle_press(Message::CloseTab(index));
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
        let (width, height) = look::NEW_TAB_BUTTON;
        let plus =
            container(path_icon(look::PLUS, 14.0, 2.0, p.text_secondary)).center(Length::Fill);
        let new = button(plus)
            .width(width)
            .height(height)
            .padding(0)
            .on_press(Message::Action(Action::NewTab))
            .style(look::new_tab);
        let tabs = tabs.push(container(new).center_y(Length::Fill).padding(Padding {
            left: metrics::GAP_TIGHT,
            ..Padding::ZERO
        }));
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
                    self.pane_view(pane, focused, lights)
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

    /// One pane: its blocks and prompt when its shell marks them, else the classic grid.
    fn pane_view<'a>(
        &'a self,
        pane: &'a Pane,
        focused: bool,
        highlights: Option<Highlights>,
    ) -> Element<'a, Message> {
        let font_size = self.font_size;
        let keys = focused && self.palette.is_none();
        responsive(move |room| {
            let cell = grid::cell_size(font_size);
            let size = GridSize::fitting(
                room.width - 2.0 * look::GRID_INSET,
                room.height - 2.0 * look::PADDING,
                cell,
            );
            let alternate = pane
                .mode()
                .contains(alacritty_terminal::term::TermMode::ALT_SCREEN);
            if !pane.session.integrated || alternate {
                return grid::grid(pane, keys, font_size, highlights.clone(), size)
                    .padding(look::GRID_INSET, look::PADDING)
                    .into();
            }
            self.blocks_view(pane, keys, size)
        })
        .into()
    }

    /// The blocks of a pane, the running command's, and the prompt at the bottom.
    fn blocks_view<'a>(
        &'a self,
        pane: &'a Pane,
        keys: bool,
        size: GridSize,
    ) -> Element<'a, Message> {
        let mut list = Column::new().spacing(look::BLOCK_GAP);
        for block in &pane.session.blocks {
            list = list.push(self.block_view(pane, block));
        }
        if let Some(running) = &pane.session.running {
            let header = self.header(
                running.directory.as_deref(),
                running.branch.clone(),
                &running.command,
                look::status(None, false, running.started.elapsed()),
                None,
                Vec::new(),
            );
            let (first, rows) = pane.output_rows(running.start);
            let live = grid::grid(pane, keys, self.font_size, None, size)
                .rows(rows)
                .from_row(first);
            list = list.push(
                container(column![header, live].spacing(look::BLOCK_ROW_GAP))
                    .padding([look::BLOCK_PADDING.0, look::BLOCK_PADDING.1])
                    .width(Length::Fill)
                    .style(look::block(false)),
            );
        }
        let (side, top) = look::BODY_PADDING;
        let list = sherlock_ui::scroll::scroll(list.padding(Padding {
            top,
            right: side,
            bottom: look::BLOCK_GAP,
            left: side,
        }))
        .anchor_bottom()
        .height(Length::Fill);
        let mut column = Column::new().push(list).height(Length::Fill);
        if pane.session.running.is_none() {
            column = column.push(container(self.prompt(pane, keys, size)).padding([0.0, side]));
        }
        container(column)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(look::body)
            .into()
    }

    /// A block's header: the folder, the branch, the command; its status and its buttons.
    fn header<'a>(
        &self,
        directory: Option<&std::path::Path>,
        branch: Option<String>,
        command: &str,
        status: String,
        failed: Option<bool>,
        buttons: Vec<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        let p = color::palette();
        let mut line = Row::new()
            .spacing(metrics::GAP_ICON)
            .align_y(Alignment::Center);
        if let Some(directory) = directory {
            line = line.push(pill(
                Pill::Folder,
                Some(Icon::Folder),
                folder_name(directory),
            ));
        }
        if let Some(branch) = branch {
            line = line.push(pill(Pill::Branch, None, branch));
        }
        line = line.push(
            ui::ellipsis(command.to_owned())
                .font(typography::CODE_MEDIUM)
                .size(look::FONT_SIZE)
                .color(p.text_primary)
                .width(Length::Fill),
        );
        let (tint, mark) = match failed {
            Some(true) => (p.salmon_text, Some(Icon::Close)),
            Some(false) => (p.accent_text, Some(Icon::Check)),
            None => (p.text_tertiary, None),
        };
        let mut state = Row::new().spacing(6.0).align_y(Alignment::Center);
        if let Some(mark) = mark {
            state = state.push(ui::icon(mark, look::STATUS_ICON, tint));
        }
        state = state.push(small(status, tint));
        line = line.push(state);
        for button in buttons {
            line = line.push(button);
        }
        line.into()
    }

    fn block_view<'a>(&'a self, pane: &'a Pane, block: &'a Block) -> Element<'a, Message> {
        let id = pane.id;
        let mut body = Column::new().spacing(look::BLOCK_ROW_GAP);
        if !block.command.is_empty() {
            let failed = block.code.map(|code| code != 0);
            let buttons = vec![
                small_button(
                    t::BLOCK_COPY.get().to_owned(),
                    look::BLOCK_BUTTON_HEIGHT,
                    Message::Block(id, block.id, BlockAction::Copy),
                ),
                small_button(
                    t::BLOCK_RERUN.get().to_owned(),
                    look::BLOCK_BUTTON_HEIGHT,
                    Message::Block(id, block.id, BlockAction::Rerun),
                ),
            ];
            body = body.push(self.header(
                block.directory.as_deref(),
                block.branch.clone(),
                &block.command,
                look::status(block.code, block.finished, block.duration),
                failed,
                buttons,
            ));
        } else {
            body = body.push(small(t::INTRO.get(), color::palette().text_tertiary));
        }
        let fold = block.fold();
        if fold.shown > 0 {
            let rows = &block.output.rows[fold.hidden..];
            body = body.push(crate::output::output(rows, self.font_size, (id, block.id)));
        }
        if fold.hidden > 0 {
            body = body.push(small_button(
                look::folded(fold.hidden),
                look::FOLD_BUTTON_HEIGHT,
                Message::Block(id, block.id, BlockAction::Fold),
            ));
        } else if block.expanded
            && block.output.len() > look::FOLD_FROM
            && !block.command.is_empty()
        {
            body = body.push(small_button(
                t::FOLD_HIDE.get().to_owned(),
                look::FOLD_BUTTON_HEIGHT,
                Message::Block(id, block.id, BlockAction::Fold),
            ));
        }
        if let Some(help) = self.help.get(&(id, block.id)) {
            body = body.push(self.sherlock(id, block.id, help));
        }
        container(body)
            .padding([look::BLOCK_PADDING.0, look::BLOCK_PADDING.1])
            .width(Length::Fill)
            .style(look::block(block.failed()))
            .into()
    }

    /// Sherlock under a failed block: his word and « Corriger » / « Expliquer »; his command
    /// once asked, which runs only on « Lancer ».
    fn sherlock<'a>(&self, pane: u64, block: u64, help: &'a Help) -> Element<'a, Message> {
        let p = color::palette();
        let ink = p.text_on_cream;
        let words = |content: String| {
            text(content)
                .font(typography::UI)
                .size(typography::UI_SIZE)
                .color(ink)
                .width(Length::Fill)
        };
        let action = |label: &str, primary: bool, what: BlockAction| -> Element<'a, Message> {
            button(
                container(
                    text(label.to_owned())
                        .font(typography::UI_SEMIBOLD)
                        .size(typography::UI_SIZE),
                )
                .center_y(Length::Fill),
            )
            .height(look::SHERLOCK_BUTTON_HEIGHT)
            .padding([0.0, look::SHERLOCK_BUTTON_PADDING])
            .on_press(Message::Block(pane, block, what))
            .style(look::sherlock_button(primary))
            .into()
        };
        let mark = svg(svg::Handle::from_memory(
            sherlock_ui::app_icon::AppIcon::Sherlock
                .at(look::SHERLOCK_MARK, 1.0)
                .as_bytes(),
        ))
        .width(look::SHERLOCK_MARK)
        .height(look::SHERLOCK_MARK);
        let content: Element<'a, Message> = match help {
            Help::Dismissed => return space().into(),
            Help::Said(said) => row![
                words(said.clone()),
                action(t::SHERLOCK_FIX.get(), true, BlockAction::Fix),
                action(t::SHERLOCK_EXPLAIN.get(), false, BlockAction::Explain),
            ]
            .spacing(look::SHERLOCK_GAP)
            .align_y(Alignment::Center)
            .into(),
            Help::Asking => row![words(t::SHERLOCK_ASKING.get().to_owned())]
                .align_y(Alignment::Center)
                .into(),
            Help::NoFix => row![
                words(t::SHERLOCK_NO_FIX.get().to_owned()),
                action(t::SHERLOCK_EXPLAIN.get(), false, BlockAction::Explain),
            ]
            .spacing(look::SHERLOCK_GAP)
            .align_y(Alignment::Center)
            .into(),
            Help::Proposed {
                command,
                destructive,
            } => {
                let mut said = Column::new()
                    .spacing(4.0)
                    .push(words(t::SHERLOCK_PROPOSAL.get().to_owned()))
                    .push(
                        text(command.clone())
                            .font(typography::CODE_MEDIUM)
                            .size(look::FONT_SIZE)
                            .color(ink),
                    );
                if *destructive {
                    said = said.push(
                        text(t::SHERLOCK_DESTRUCTIVE.get())
                            .font(typography::UI)
                            .size(typography::SMALL_SIZE)
                            // On the cream, the light theme's salmon reads in both themes.
                            .color(color::Palette::LIGHT.salmon_text),
                    );
                }
                row![
                    said.width(Length::Fill),
                    action(t::SHERLOCK_RUN.get(), true, BlockAction::RunFix),
                    action(t::SHERLOCK_CANCEL.get(), false, BlockAction::Dismiss),
                ]
                .spacing(look::SHERLOCK_GAP)
                .align_y(Alignment::Center)
                .into()
            }
        };
        let [top, right, bottom, left] = look::SHERLOCK_PADDING;
        container(
            row![mark, content]
                .spacing(look::SHERLOCK_GAP)
                .align_y(Alignment::Center),
        )
        .padding(Padding {
            top,
            right,
            bottom,
            left,
        })
        .width(Length::Fill)
        .style(look::sherlock)
        .into()
    }

    /// The prompt: the segments of the folder, its branch and changes, its toolchain and
    /// containers, the time; then the line being typed, the history's suggestion after it.
    fn prompt<'a>(&'a self, pane: &'a Pane, keys: bool, size: GridSize) -> Element<'a, Message> {
        let p = color::palette();
        let context = &pane.context;
        let mut segments = Row::new()
            .spacing(look::PILL_GAP)
            .align_y(Alignment::Center);
        if let Some(folder) = pane.folder() {
            segments = segments.push(pill(
                Pill::Folder,
                Some(Icon::Folder),
                crate::context::tilde(&folder),
            ));
        }
        if let Some(git) = &context.git
            && let Some(name) = context.branch()
        {
            segments = segments.push(pill(
                Pill::Branch,
                None,
                look::branch(&name, git.changed, git.ahead, git.behind),
            ));
        }
        if let Some(toolchain) = &context.toolchain {
            segments = segments.push(pill(Pill::Toolchain, None, toolchain_label(toolchain)));
        }
        let running = context.running();
        if running > 0 {
            segments = segments.push(pill(
                Pill::Containers,
                Some(Icon::Cube),
                look::containers(running),
            ));
        }
        segments = segments.push(space::horizontal()).push(small(
            self.clock.clone().unwrap_or_else(crate::context::clock),
            p.text_tertiary,
        ));
        let typed = pane.typed();
        let ghost = match (&typed, pane.shell) {
            // fish suggests by itself.
            (_, crate::integration::Shell::Fish) => None,
            (Some((typed, true)), _) if !typed.trim().is_empty() => self
                .history
                .suggest(typed)
                .filter(|s| !s.contains('\n'))
                .map(|s| s[typed.len()..].to_owned()),
            _ => None,
        };
        let has_ghost = ghost.is_some();
        let live = grid::grid(pane, keys, self.font_size, None, size)
            .rows(pane.used_rows())
            .prompt(ghost);
        let line = grid::cell_size(self.font_size).1;
        let chevron = container(path_icon(
            Icon::Chevron.path(),
            look::CHEVRON,
            look::CHEVRON_STROKE,
            p.accent_text,
        ))
        .center_y(line);
        let mut input = row![chevron, live]
            .spacing(metrics::GAP_ICON)
            .align_y(Alignment::Start);
        if has_ghost {
            let (vertical, horizontal) = look::CHIP_PADDING;
            input = input.push(
                container(
                    text(t::SUGGEST_ACCEPT.get())
                        .font(typography::UI)
                        .size(typography::BADGE_SIZE),
                )
                .padding([vertical, horizontal])
                .style(look::chip),
            );
        }
        container(column![segments, input].spacing(look::PROMPT_GAP))
            .padding(look::PROMPT_PADDING)
            .width(Length::Fill)
            .style(look::prompt)
            .into()
    }

    /// The project's sidebar: its recipes, its containers, where the recipes come from.
    fn sidebar(&self) -> Element<'_, Message> {
        let p = color::palette();
        let context = self.focused().map(|pane| &pane.context);
        let mut list = Column::new().spacing(look::SIDEBAR_GAP);
        list = list.push(container(ui::section_label(t::RECIPES.get())).padding([0.0, 2.0]));
        let found = context.and_then(|c| c.recipes.as_ref());
        match found {
            Some(found) => {
                for recipe in &found.recipes {
                    let play = container(
                        svg(svg::Handle::from_memory(look::play_svg().into_bytes()))
                            .width(look::PLAY_GLYPH)
                            .height(look::PLAY_GLYPH)
                            .style(|_, _| svg::Style {
                                color: Some(color::DEEPEST.into()),
                            }),
                    )
                    .center(look::PLAY)
                    .style(look::dot(p.accent));
                    let mut words = Column::new().push(
                        ui::ellipsis(recipe.command())
                            .font(typography::CODE)
                            .size(look::FONT_SIZE)
                            .color(p.text_primary),
                    );
                    if let Some(description) = &recipe.description {
                        words = words.push(
                            ui::ellipsis(description.clone())
                                .size(typography::BADGE_SIZE)
                                .color(p.text_secondary),
                        );
                    }
                    list = list.push(
                        button(
                            row![play, words]
                                .spacing(metrics::GAP_ICON)
                                .align_y(Alignment::Center),
                        )
                        .width(Length::Fill)
                        .height(look::RECIPE_HEIGHT)
                        .padding([0.0, 10.0])
                        .on_press(Message::RunRecipe(recipe.command()))
                        .style(look::recipe),
                    );
                }
            }
            None => list = list.push(small(t::NO_RECIPES.get(), p.text_secondary)),
        }
        let services = context.map(|c| c.services.as_slice()).unwrap_or_default();
        if !services.is_empty() {
            list = list.push(
                container(ui::section_label(t::PROJECT_CONTAINERS.get())).padding(Padding {
                    top: 10.0,
                    left: 2.0,
                    ..Padding::ZERO
                }),
            );
            for service in services {
                let (tint, state) = match service.state {
                    ServiceState::Running => (p.accent, t::CONTAINER_RUNNING.get()),
                    ServiceState::Paused => (p.amber, t::CONTAINER_PAUSED.get()),
                    ServiceState::Stopped => (p.text_tertiary, t::CONTAINER_STOPPED.get()),
                };
                let head = row![
                    container(space())
                        .width(look::CONTAINER_DOT)
                        .height(look::CONTAINER_DOT)
                        .style(look::dot(tint)),
                    ui::ellipsis(service.name.clone())
                        .font(typography::CODE)
                        .size(look::FONT_SIZE)
                        .color(p.text_primary)
                        .width(Length::Fill),
                    small(state, p.text_secondary),
                ]
                .spacing(metrics::GAP_ICON)
                .align_y(Alignment::Center);
                let mut card = Column::new().spacing(6.0).push(head);
                if service.state == ServiceState::Running
                    && let Some(container_name) = &service.container
                {
                    card = card.push(
                        button(
                            container(small(t::CONTAINER_OPEN.get(), p.text_primary))
                                .center_y(Length::Fill),
                        )
                        .height(look::OPEN_IN_HEIGHT)
                        .padding([0.0, 10.0])
                        .on_press(Message::OpenContainer(container_name.clone()))
                        .style(look::outlined),
                    );
                }
                let (vertical, horizontal) = look::CONTAINER_PADDING;
                list = list.push(
                    container(card)
                        .padding([vertical, horizontal])
                        .width(Length::Fill)
                        .style(look::container_card),
                );
            }
        }
        let mut side = Column::new().push(sherlock_ui::scroll::scroll(list).height(Length::Fill));
        if let Some(found) = found {
            let file = found
                .file
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            side = side.push(
                container(
                    text(look::recipes_note(&file))
                        .font(typography::UI)
                        .size(typography::SMALL_SIZE)
                        .line_height(text::LineHeight::Relative(1.45))
                        .color(p.text_secondary),
                )
                .padding([0.0, 2.0]),
            );
        }
        let (vertical, horizontal) = look::SIDEBAR_PADDING;
        container(side)
            .width(look::SIDEBAR_WIDTH)
            .height(Length::Fill)
            .padding([vertical, horizontal])
            .style(look::sidebar)
            .into()
    }

    /// The bar of hints: the board's four keys, the shell on the right.
    fn hint_bar(&self) -> Element<'_, Message> {
        let tint = color::palette().text_tertiary;
        let mut line = Row::new()
            .spacing(look::HINT_GAP)
            .align_y(Alignment::Center);
        for hint in [
            t::HINT_COMPLETE,
            t::HINT_HISTORY,
            t::HINT_PALETTE,
            t::HINT_ASK,
        ] {
            line = line.push(small(hint.get(), tint));
        }
        let shell = self
            .focused()
            .map(|pane| match pane.shell {
                crate::integration::Shell::Bash => "bash",
                crate::integration::Shell::Zsh => "zsh",
                crate::integration::Shell::Fish => "fish",
                crate::integration::Shell::Other => "",
            })
            .unwrap_or_default();
        line = line.push(space::horizontal()).push(small(shell, tint));
        container(line)
            .width(Length::Fill)
            .height(look::HINT_BAR_HEIGHT)
            .padding([0.0, look::HINT_PADDING])
            .center_y(look::HINT_BAR_HEIGHT)
            .style(look::sidebar)
            .into()
    }

    /// The palette, the history or the question to Sherlock, over a veil.
    fn palette_layer(&self) -> Element<'_, Message> {
        let Some(palette) = &self.palette else {
            return space().into();
        };
        let placeholder = match palette.mode {
            PaletteMode::Commands => t::PALETTE_FIELD.get(),
            PaletteMode::History => t::HISTORY_FIELD.get(),
            PaletteMode::Ask => t::ASK_FIELD.get(),
        };
        let field = ui::text_field(placeholder, &palette.query, Some(Message::PaletteInput))
            .id(PALETTE_FIELD)
            .on_submit(Message::PaletteSubmit)
            .width(Length::Fill);
        let mut list = Column::new().spacing(2.0);
        if palette.mode != PaletteMode::Ask {
            let entries = self.palette_entries();
            if entries.is_empty() {
                list = list.push(
                    container(ui::description(t::PALETTE_EMPTY.get()))
                        .padding([metrics::GAP_ICON, metrics::GAP_ICON]),
                );
            }
            let first = palette.chosen.saturating_sub(look::PALETTE_ITEMS - 1);
            for (index, entry) in entries
                .iter()
                .enumerate()
                .skip(first)
                .take(look::PALETTE_ITEMS)
            {
                let p = color::palette();
                let (label, detail, code) = match entry {
                    Entry::Action(_, label, keys) => {
                        ((*label).to_owned(), keys.map(str::to_owned), false)
                    }
                    Entry::Recipe(command, description) => {
                        (look::palette_recipe(command), description.clone(), false)
                    }
                    Entry::History(command) => (
                        command.lines().next().unwrap_or_default().to_owned(),
                        None,
                        true,
                    ),
                };
                let font = if code {
                    typography::CODE
                } else {
                    typography::UI
                };
                let mut line = row![ui::ellipsis(label).font(font).width(Length::Fill)]
                    .spacing(metrics::GAP_ICON)
                    .align_y(Alignment::Center);
                if let Some(detail) = detail {
                    line = line.push(small(detail, p.text_tertiary));
                }
                list = list.push(
                    button(container(line).center_y(Length::Fill))
                        .width(Length::Fill)
                        .height(look::PALETTE_ITEM_HEIGHT)
                        .padding([0.0, metrics::GAP_ICON])
                        .on_press(Message::PaletteChoose(index))
                        .style(look::palette_item(index == palette.chosen)),
                );
            }
        }
        let panel = ui::floating_panel(
            column![field, list].spacing(metrics::GAP_ICON),
            look::PALETTE_WIDTH,
        );
        let veil = mouse_area(
            container(space())
                .width(Length::Fill)
                .height(Length::Fill)
                .style(theme::scrim),
        )
        .on_press(Message::ClosePalette);
        let x = ((self.size.width - look::PALETTE_WIDTH) / 2.0).max(0.0);
        stack![veil, pin(panel).x(x).y(look::PALETTE_TOP)]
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

/// A line across the window, and down it.
fn rule<'a>() -> Element<'a, Message> {
    container(Space::new())
        .width(Length::Fill)
        .height(metrics::BORDER_WIDTH)
        .style(look::rule)
        .into()
}

fn rule_vertical<'a>() -> Element<'a, Message> {
    container(Space::new())
        .width(metrics::BORDER_WIDTH)
        .height(Length::Fill)
        .style(look::rule)
        .into()
}

/// The entries and the separators of the menu.
fn entries_count(menu: &Menu) -> (usize, usize) {
    if menu.link.is_some() { (10, 4) } else { (8, 3) }
}
