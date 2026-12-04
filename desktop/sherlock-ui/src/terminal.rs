//! Inquiry, the terminal (lot T-01): its sizes, its colors and its texts. The Terminal board
//! gives the window, the tab bar and the colors of the text; the sixteen colors of the programs
//! are drawn from the identity (the green, amber, salmon, blues and cream) for both themes. See
//! `docs/terminal.md`.

use crate::color::{self, Color, Theme};
use crate::i18n::Tr;

/// Default size of the window, and its smallest.
pub const WINDOW: (f32, f32) = (980.0, 620.0);
pub const MIN_WINDOW: (f32, f32) = (420.0, 260.0);
/// The text: JetBrains Mono at 12.5 on lines of 20, as the Terminal board's blocks.
pub const FONT_SIZE: f32 = 12.5;
pub const LINE_RATIO: f32 = 1.6;
/// What Ctrl + plus and Ctrl + minus reach, and their step.
pub const FONT_SIZE_RANGE: (f32, f32) = (8.0, 28.0);
pub const FONT_SIZE_STEP: f32 = 1.0;
/// Advance of a JetBrains Mono glyph, in em: 600 units of its 1000. The renderer measures it;
/// this is what a test compares that measure with.
pub const ADVANCE: f32 = 0.6;
/// Room around the cells, as the blocks of the board.
pub const PADDING: f32 = 8.0;
/// The tab bar of the board: its height, a tab's padding, the line under the active one and
/// its dot.
pub const TAB_BAR_HEIGHT: f32 = 38.0;
pub const TAB_PADDING: f32 = 14.0;
pub const TAB_MAX_WIDTH: f32 = 280.0;
pub const TAB_LINE: f32 = 2.0;
pub const TAB_DOT: f32 = 7.0;
/// The button that opens a tab: its size and radius.
pub const NEW_TAB_BUTTON: (f32, f32) = (28.0, 26.0);
pub const NEW_TAB_RADIUS: f32 = 7.0;
/// The square of the application in the title bar.
pub const TITLE_BADGE: f32 = 18.0;
/// Gap between two panes, which a drag resizes.
pub const PANE_GAP: f32 = 2.0;
/// Lines kept above the screen.
pub const SCROLLBACK: usize = 10_000;
/// Lines a turn of the wheel scrolls.
pub const WHEEL_LINES: i32 = 3;
/// The underline of a link, a cursor beam or underline, in pixels.
pub const STROKE: f32 = 1.0;
pub const CURSOR_BEAM: f32 = 2.0;
/// The search bar: its width and height.
pub const SEARCH_WIDTH: f32 = 320.0;
pub const SEARCH_HEIGHT: f32 = 44.0;
/// The context menu's width.
pub const MENU_WIDTH: f32 = 300.0;
/// Sherlock's panel beside the panes, and its padding.
pub const PANEL_WIDTH: f32 = 380.0;
pub const PANEL_PADDING: f32 = 16.0;
/// A block's output folds past this many rows, keeping its last rows: one for a success (its
/// summary), more for a failure (the error is at its end). The Terminal board.
pub const FOLD_FROM: usize = 12;
pub const FOLD_KEEP: usize = 1;
pub const FOLD_KEEP_FAILED: usize = 8;
/// The column of blocks: its padding (sides, top) and the gap between two blocks.
pub const BODY_PADDING: (f32, f32) = (16.0, 14.0);
pub const BLOCK_GAP: f32 = 10.0;
/// A block: its padding (vertical, horizontal), radius, and the gap between its rows.
pub const BLOCK_PADDING: (f32, f32) = (10.0, 12.0);
pub const BLOCK_RADIUS: f32 = 12.0;
pub const BLOCK_ROW_GAP: f32 = 6.0;
/// What the grid of a pane loses on each side to the blocks around it: the column's padding,
/// the block's and its border. The live grid and the blocks share their columns.
pub const GRID_INSET: f32 = BODY_PADDING.0 + BLOCK_PADDING.1 + 1.0;
/// The segments of a header and of the prompt: height, padding, radius, icon, text size.
pub const PILL_HEIGHT: f32 = 24.0;
pub const PILL_PADDING: f32 = 10.0;
pub const PILL_RADIUS: f32 = 12.0;
pub const PILL_ICON: f32 = 13.0;
pub const PILL_TEXT: f32 = 12.0;
pub const PILL_GAP: f32 = 6.0;
/// A block's buttons (« Copier », « Relancer ») and the one that unfolds its output.
pub const BLOCK_BUTTON_HEIGHT: f32 = 24.0;
pub const BLOCK_BUTTON_PADDING: f32 = 9.0;
pub const BLOCK_BUTTON_RADIUS: f32 = 7.0;
pub const FOLD_BUTTON_HEIGHT: f32 = 22.0;
pub const FOLD_BUTTON_RADIUS: f32 = 6.0;
/// The status of a block: its icon.
pub const STATUS_ICON: f32 = 14.0;
/// Sherlock under a failed block: padding (top, right, bottom, left), gap, his mark, buttons.
pub const SHERLOCK_PADDING: [f32; 4] = [8.0, 12.0, 8.0, 8.0];
pub const SHERLOCK_GAP: f32 = 12.0;
pub const SHERLOCK_MARK: f32 = 30.0;
pub const SHERLOCK_BUTTON_HEIGHT: f32 = 30.0;
pub const SHERLOCK_BUTTON_PADDING: f32 = 12.0;
pub const SHERLOCK_BUTTON_RADIUS: f32 = 8.0;
pub const SHERLOCK_BUTTON_BORDER: f32 = 1.5;
/// The prompt at the bottom: padding, gap, the chevron, the hint to accept a suggestion.
pub const PROMPT_PADDING: f32 = 12.0;
pub const PROMPT_GAP: f32 = 8.0;
pub const CHEVRON: f32 = 16.0;
pub const CHEVRON_STROKE: f32 = 2.6;
pub const CHIP_PADDING: (f32, f32) = (2.0, 7.0);
pub const CHIP_RADIUS: f32 = 6.0;
/// The project's sidebar: width, padding (vertical, horizontal), gap; a recipe's button, its
/// play mark; a container's card and its dot; the button that opens a terminal in it.
pub const SIDEBAR_WIDTH: f32 = 264.0;
pub const SIDEBAR_PADDING: (f32, f32) = (14.0, 12.0);
pub const SIDEBAR_GAP: f32 = 8.0;
pub const RECIPE_HEIGHT: f32 = 44.0;
pub const RECIPE_RADIUS: f32 = 10.0;
pub const PLAY: f32 = 24.0;
pub const PLAY_GLYPH: f32 = 12.0;
pub const CONTAINER_PADDING: (f32, f32) = (10.0, 12.0);
pub const CONTAINER_DOT: f32 = 8.0;
pub const OPEN_IN_HEIGHT: f32 = 26.0;
/// The sidebar shows from this width of the window.
pub const SIDEBAR_FROM: f32 = 900.0;
/// The bar of hints at the bottom: height, gap, padding.
pub const HINT_BAR_HEIGHT: f32 = 30.0;
pub const HINT_GAP: f32 = 18.0;
pub const HINT_PADDING: f32 = 16.0;
/// The palette (Ctrl + K), the history (Ctrl + R) and the question to Sherlock: width, room
/// from the top, an entry's height, entries shown.
pub const PALETTE_WIDTH: f32 = 560.0;
pub const PALETTE_TOP: f32 = 72.0;
pub const PALETTE_ITEM_HEIGHT: f32 = 34.0;
pub const PALETTE_ITEMS: usize = 9;
/// What « Expliquer la dernière erreur » sends at most: lines of output, bytes in all.
pub const EXPLAIN_LINES: usize = 120;
pub const EXPLAIN_BYTES: usize = 8 * 1024;

/// Icons of the Terminal board that the library does not have, on the same grid and stroke:
/// the sandbox's flask (the board's), the plus of a new tab, the chevron of the prompt is
/// `Icon::Chevron`. The play mark of a recipe is filled (`play_svg`).
pub const FLASK: &str =
    "M9 3h6M10 3v6.2L4.8 18a2 2 0 0 0 1.7 3h11a2 2 0 0 0 1.7-3L14 9.2V3M7.5 14.5h9";
pub const PLUS: &str = "M12 5v14M5 12h14";

/// An icon of `path` on the library's grid, stroked `stroke` wide in black (recolored when drawn).
pub fn icon_svg(path: &str, stroke: f32) -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" \
         stroke=\"#000\" stroke-width=\"{stroke}\" stroke-linecap=\"round\" \
         stroke-linejoin=\"round\"><path d=\"{path}\"/></svg>"
    )
}

/// The play mark of a recipe: a filled triangle, as the board draws it.
pub fn play_svg() -> String {
    "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><path d=\"M8 5v14l11-7z\" \
     fill=\"#000\"/></svg>"
        .to_owned()
}

/// The segments of a block's header and of the prompt: background, then text. The same in
/// both themes, as the board's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pill {
    Folder,
    Branch,
    Toolchain,
    Containers,
}

impl Pill {
    pub const fn colors(self) -> (Color, Color) {
        match self {
            Self::Folder => (color::BLUE_DARK, color::CREAM),
            Self::Branch => (color::AMBER, color::DEEPEST),
            Self::Toolchain => (TOOLCHAIN, color::CREAM),
            Self::Containers => (color::BLUE_BRIGHT, color::DEEPEST),
        }
    }
}

/// The toolchain's segment, a slate between the night blue and the greys.
pub const TOOLCHAIN: Color = Color::rgb(0x3A, 0x4A, 0x63);
/// The edge of a failed block, and of the prompt.
pub const FAILED_EDGE: Color = Color::rgba(246, 181, 166, 0.45);
pub const PROMPT_EDGE: Color = Color::rgba(133, 197, 149, 0.45);

/// The colors of a terminal in one theme.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Colors {
    pub background: Color,
    pub foreground: Color,
    pub cursor: Color,
    /// The text under the block cursor.
    pub cursor_text: Color,
    pub selection: Color,
    pub search_match: Color,
    pub search_current: Color,
    pub search_current_text: Color,
    pub link: Color,
    /// Black, red, green, yellow, blue, magenta, cyan, white, then their bright versions.
    pub ansi: [Color; 16],
}

/// The dark theme: the board's terminal on the darkest background, its text `#DCE4EE`.
pub const DARK: Colors = Colors {
    background: color::DEEPEST,
    foreground: Color::rgb(0xDC, 0xE4, 0xEE),
    cursor: color::ACCENT,
    cursor_text: color::DEEPEST,
    selection: Color::rgba(91, 163, 208, 0.36),
    search_match: Color::rgba(240, 196, 138, 0.30),
    search_current: color::AMBER,
    search_current_text: color::DEEPEST,
    link: color::BLUE_LIGHT,
    ansi: [
        Color::rgb(0x1B, 0x26, 0x3A),
        Color::rgb(0xE8, 0x87, 0x7A),
        color::ACCENT,
        color::AMBER,
        color::BLUE_BRIGHT,
        Color::rgb(0xC3, 0x9F, 0xE0),
        Color::rgb(0x6F, 0xC6, 0xC8),
        color::TEXT_SECONDARY,
        Color::rgb(0x84, 0x92, 0xA8),
        color::SALMON,
        Color::rgb(0xA9, 0xDD, 0xB6),
        Color::rgb(0xF7, 0xDA, 0xB1),
        color::BLUE_LIGHT,
        Color::rgb(0xDA, 0xC4, 0xEE),
        Color::rgb(0xA3, 0xDF, 0xE0),
        color::TEXT_PRIMARY,
    ],
};

/// The light theme: night blue on the light background, each color darkened to keep a
/// contrast of 4.5 to 1.
pub const LIGHT: Colors = Colors {
    background: Color::rgb(0xF6, 0xF8, 0xFB),
    foreground: Color::rgb(0x14, 0x23, 0x3B),
    cursor: Color::rgb(0x2F, 0x7A, 0x52),
    cursor_text: Color::rgb(0xFF, 0xFF, 0xFF),
    selection: Color::rgba(91, 163, 208, 0.32),
    search_match: Color::rgba(240, 196, 138, 0.55),
    search_current: Color::rgb(0x94, 0x57, 0x0A),
    search_current_text: Color::rgb(0xFF, 0xFF, 0xFF),
    link: color::BLUE_DARK,
    ansi: [
        Color::rgb(0x14, 0x23, 0x3B),
        Color::rgb(0xB0, 0x3A, 0x2A),
        Color::rgb(0x24, 0x6E, 0x45),
        Color::rgb(0x85, 0x55, 0x00),
        color::BLUE_DARK,
        Color::rgb(0x7A, 0x4A, 0xA8),
        Color::rgb(0x16, 0x6C, 0x72),
        Color::rgb(0x5C, 0x6A, 0x80),
        Color::rgb(0x4F, 0x5E, 0x75),
        Color::rgb(0xA0, 0x30, 0x22),
        Color::rgb(0x1E, 0x60, 0x3C),
        Color::rgb(0x75, 0x4A, 0x00),
        Color::rgb(0x23, 0x55, 0x7A),
        Color::rgb(0x6A, 0x3E, 0x96),
        Color::rgb(0x12, 0x5E, 0x63),
        Color::rgb(0x0B, 0x12, 0x20),
    ],
};

/// The colors of `theme`.
pub const fn colors_of(theme: Theme) -> &'static Colors {
    match theme {
        Theme::Dark => &DARK,
        Theme::Light => &LIGHT,
    }
}

/// The colors of the active theme (`color::active`).
pub fn colors() -> &'static Colors {
    colors_of(color::active())
}

/// The 256 colors of xterm: the sixteen of the theme, a cube of 6 × 6 × 6, 24 greys.
pub fn indexed(colors: &Colors, index: u8) -> Color {
    const STEPS: [u8; 6] = [0, 95, 135, 175, 215, 255];
    match index {
        0..=15 => colors.ansi[usize::from(index)],
        16..=231 => {
            let i = index - 16;
            let step = |n: u8| STEPS[usize::from(n)];
            Color::rgb(step(i / 36), step((i / 6) % 6), step(i % 6))
        }
        _ => {
            let grey = 8 + (index - 232) * 10;
            Color::rgb(grey, grey, grey)
        }
    }
}

/// The height of a cell for a text `size`, in whole pixels: the lines never blur.
pub fn cell_height(size: f32) -> f32 {
    (size * LINE_RATIO).round()
}

/// « réussi en 12 s », « code 1, après 2 s », « terminé en 3 s » (no code given), « en cours ».
pub fn status(code: Option<i32>, finished: bool, duration: std::time::Duration) -> String {
    let duration = duration_text(duration);
    match (finished, code) {
        (false, _) => crate::t!("terminal-status-running", duration = duration),
        (true, Some(0)) => crate::t!("terminal-status-ok", duration = duration),
        (true, Some(code)) => crate::t!("terminal-status-failed", code = code, duration = duration),
        (true, None) => crate::t!("terminal-status-ended", duration = duration),
    }
}

/// « 340 ms », « 12 s », « 3 min 05 s », « 1 h 02 min ».
pub fn duration_text(duration: std::time::Duration) -> String {
    let ms = duration.as_millis();
    if ms < 1000 {
        return crate::t!("terminal-duration-ms", ms = ms as u64);
    }
    let seconds = duration.as_secs();
    if seconds < 60 {
        return crate::t!("terminal-duration-s", s = seconds);
    }
    if seconds < 3600 {
        return crate::t!(
            "terminal-duration-min",
            m = seconds / 60,
            s = format!("{:02}", seconds % 60)
        );
    }
    crate::t!(
        "terminal-duration-h",
        h = seconds / 3600,
        m = format!("{:02}", (seconds % 3600) / 60)
    )
}

/// « Afficher les 38 lignes repliées ».
pub fn folded(count: usize) -> String {
    crate::t!("terminal-fold-show", count = count)
}

/// « main, 2 modifiés, 1 à pousser »: the branch and what differs.
pub fn branch(name: &str, changed: usize, ahead: usize, behind: usize) -> String {
    let mut parts = vec![name.to_owned()];
    if changed > 0 {
        parts.push(crate::t!("terminal-git-changed", count = changed));
    }
    if ahead > 0 {
        parts.push(crate::t!("terminal-git-ahead", count = ahead));
    }
    if behind > 0 {
        parts.push(crate::t!("terminal-git-behind", count = behind));
    }
    parts.join(", ")
}

/// « 3 conteneurs ».
pub fn containers(count: usize) -> String {
    crate::t!("terminal-containers", count = count)
}

/// « bac à sable : essai-smithay », « conteneur : builder »: a tab in a sandbox or container.
pub fn sandbox_tab(name: &str) -> String {
    crate::t!("terminal-sandbox-tab", name = name)
}

pub fn container_tab(name: &str) -> String {
    crate::t!("terminal-container-tab", name = name)
}

/// « Les recettes sont lues dans le justfile. Un clic les lance dans un nouveau bloc. »
pub fn recipes_note(file: &str) -> String {
    crate::t!("terminal-recipes-note", file = file)
}

/// « Recette : just verify » in the palette.
pub fn palette_recipe(command: &str) -> String {
    crate::t!("terminal-palette-recipe", command = command)
}

/// Sherlock's first word under a failed command, when nothing more precise is known.
pub fn sherlock_generic(code: i32) -> String {
    crate::t!("terminal-sherlock-generic", code = code)
}

/// « La commande cargoo n'existe pas ici. »
pub fn sherlock_not_found(program: &str) -> String {
    crate::t!("terminal-sherlock-not-found", program = program)
}

/// The toolchain's segment: « Rust stable », « Node 20 », « Go 1.22 ».
pub fn toolchain(name: &str, version: Option<&str>) -> String {
    match version {
        Some(version) => crate::t!("terminal-toolchain", name = name, version = version),
        None => name.to_owned(),
    }
}

/// « Onglet 2 »: a tab without title.
pub fn tab_number(number: usize) -> String {
    crate::t!("terminal-tab-number", number = number)
}

/// « 3 résultats »: what the search found.
pub fn matches(count: usize) -> String {
    crate::t!("terminal-matches", count = count)
}

/// « Le programme s'est arrêté (code 1). »
pub fn exited(code: i32) -> String {
    crate::t!("terminal-exited", code = code)
}

/// The texts of the terminal (`terminal.ftl`).
pub mod text {
    use super::Tr;

    pub const APP_NAME: Tr = Tr("terminal-name");
    pub const MINIMIZE: Tr = Tr("terminal-minimize");
    pub const MAXIMIZE: Tr = Tr("terminal-maximize");
    pub const CLOSE: Tr = Tr("terminal-close");
    pub const NEW_TAB: Tr = Tr("terminal-new-tab");
    pub const CLOSE_TAB: Tr = Tr("terminal-close-tab");
    pub const COPY: Tr = Tr("terminal-copy");
    pub const PASTE: Tr = Tr("terminal-paste");
    pub const SELECT_ALL: Tr = Tr("terminal-select-all");
    pub const OPEN_LINK: Tr = Tr("terminal-open-link");
    pub const COPY_LINK: Tr = Tr("terminal-copy-link");
    pub const SPLIT_RIGHT: Tr = Tr("terminal-split-right");
    pub const SPLIT_DOWN: Tr = Tr("terminal-split-down");
    pub const CLOSE_PANE: Tr = Tr("terminal-close-pane");
    pub const SEARCH: Tr = Tr("terminal-search");
    pub const SEARCH_FIELD: Tr = Tr("terminal-search-field");
    pub const NO_MATCH: Tr = Tr("terminal-no-match");
    pub const PREVIOUS: Tr = Tr("terminal-previous");
    pub const NEXT: Tr = Tr("terminal-next");
    pub const CLEAR: Tr = Tr("terminal-clear");
    pub const EXPLAIN: Tr = Tr("terminal-explain");
    pub const EXPLAIN_NOTHING: Tr = Tr("terminal-explain-nothing");
    pub const EXPLAIN_REQUEST: Tr = Tr("terminal-explain-request");
    pub const EXPLAIN_COMMAND: Tr = Tr("terminal-explain-command");
    pub const EXPLAIN_OUTPUT: Tr = Tr("terminal-explain-output");
    pub const EXPLAIN_NOTE: Tr = Tr("terminal-explain-note");
    pub const PANEL_TITLE: Tr = Tr("terminal-panel-title");
    pub const PANEL_CLOSE: Tr = Tr("terminal-panel-close");
    pub const PANEL_LINE: Tr = Tr("terminal-panel-line");
    pub const PANEL_OPEN: Tr = Tr("terminal-panel-open");
    pub const NO_SHELL: Tr = Tr("terminal-no-shell");
    pub const BLOCK_COPY: Tr = Tr("terminal-block-copy");
    pub const BLOCK_RERUN: Tr = Tr("terminal-block-rerun");
    pub const FOLD_HIDE: Tr = Tr("terminal-fold-hide");
    pub const INTRO: Tr = Tr("terminal-intro");
    pub const SUGGEST_ACCEPT: Tr = Tr("terminal-suggest-accept");
    pub const HINT_COMPLETE: Tr = Tr("terminal-hint-complete");
    pub const HINT_HISTORY: Tr = Tr("terminal-hint-history");
    pub const HINT_PALETTE: Tr = Tr("terminal-hint-palette");
    pub const HINT_ASK: Tr = Tr("terminal-hint-ask");
    pub const RECIPES: Tr = Tr("terminal-recipes");
    pub const NO_RECIPES: Tr = Tr("terminal-no-recipes");
    pub const PROJECT_CONTAINERS: Tr = Tr("terminal-project-containers");
    pub const CONTAINER_RUNNING: Tr = Tr("terminal-container-running");
    pub const CONTAINER_PAUSED: Tr = Tr("terminal-container-paused");
    pub const CONTAINER_STOPPED: Tr = Tr("terminal-container-stopped");
    pub const CONTAINER_OPEN: Tr = Tr("terminal-container-open");
    pub const SIDEBAR: Tr = Tr("terminal-sidebar");
    pub const SHERLOCK_FIX: Tr = Tr("terminal-sherlock-fix");
    pub const SHERLOCK_EXPLAIN: Tr = Tr("terminal-sherlock-explain");
    pub const SHERLOCK_ASKING: Tr = Tr("terminal-sherlock-asking");
    pub const SHERLOCK_PROPOSAL: Tr = Tr("terminal-sherlock-proposal");
    pub const SHERLOCK_RUN: Tr = Tr("terminal-sherlock-run");
    pub const SHERLOCK_CANCEL: Tr = Tr("terminal-sherlock-cancel");
    pub const SHERLOCK_NO_FIX: Tr = Tr("terminal-sherlock-no-fix");
    pub const SHERLOCK_DESTRUCTIVE: Tr = Tr("terminal-sherlock-destructive");
    pub const SHERLOCK_DENIED: Tr = Tr("terminal-sherlock-denied");
    pub const SHERLOCK_SEAT: Tr = Tr("terminal-sherlock-seat");
    pub const SHERLOCK_NO_FILE: Tr = Tr("terminal-sherlock-no-file");
    pub const SHERLOCK_PORT: Tr = Tr("terminal-sherlock-port");
    pub const SHERLOCK_DOCKER: Tr = Tr("terminal-sherlock-docker");
    pub const SHERLOCK_NOT_GIT: Tr = Tr("terminal-sherlock-not-git");
    pub const SHERLOCK_BUILD: Tr = Tr("terminal-sherlock-build");
    pub const SHERLOCK_TESTS: Tr = Tr("terminal-sherlock-tests");
    pub const SHERLOCK_NETWORK: Tr = Tr("terminal-sherlock-network");
    pub const FIX_REQUEST: Tr = Tr("terminal-fix-request");
    pub const ASK_REQUEST: Tr = Tr("terminal-ask-request");
    pub const PALETTE_FIELD: Tr = Tr("terminal-palette-field");
    pub const HISTORY_FIELD: Tr = Tr("terminal-history-field");
    pub const ASK_FIELD: Tr = Tr("terminal-ask-field");
    pub const PALETTE_EMPTY: Tr = Tr("terminal-palette-empty");
    pub const ACTION_NEW_TAB: Tr = Tr("terminal-new-tab");
    pub const ACTION_NEW_WINDOW: Tr = Tr("terminal-new-window");
    pub const ACTION_SIDEBAR: Tr = Tr("terminal-action-sidebar");
    pub const ACTION_COPY_OUTPUT: Tr = Tr("terminal-action-copy-output");
    pub const ACTION_RERUN: Tr = Tr("terminal-action-rerun");
    pub const ACTION_ASK: Tr = Tr("terminal-action-ask");
    pub const ACTION_HISTORY: Tr = Tr("terminal-action-history");
    pub const ACTION_ZOOM_IN: Tr = Tr("terminal-action-zoom-in");
    pub const ACTION_ZOOM_OUT: Tr = Tr("terminal-action-zoom-out");
    pub const ACTION_ZOOM_RESET: Tr = Tr("terminal-action-zoom-reset");
    pub const HINT_PALETTE_ENTRY: Tr = Tr("terminal-palette-entry");
    pub const MENU_FILE: Tr = Tr("terminal-menu-file");
    pub const MENU_EDIT: Tr = Tr("terminal-menu-edit");
    pub const MENU_VIEW: Tr = Tr("terminal-menu-view");
    pub const MENU_WINDOW: Tr = Tr("terminal-menu-window");
    pub const NEXT_TAB: Tr = Tr("terminal-next-tab");
    pub const PREVIOUS_TAB: Tr = Tr("terminal-previous-tab");
}

/// The shortcuts shown in the right-click menu.
pub mod keys {
    use super::Tr;

    pub const COPY: Tr = Tr("terminal-key-copy");
    pub const PASTE: Tr = Tr("terminal-key-paste");
    pub const SELECT_ALL: Tr = Tr("terminal-key-select-all");
    pub const SPLIT_RIGHT: Tr = Tr("terminal-key-split-right");
    pub const SPLIT_DOWN: Tr = Tr("terminal-key-split-down");
    pub const SEARCH: Tr = Tr("terminal-key-search");
    pub const EXPLAIN: Tr = Tr("terminal-key-explain");
    pub const CLOSE_PANE: Tr = Tr("terminal-key-close-pane");
    pub const PALETTE: Tr = Tr("terminal-key-palette");
    pub const HISTORY: Tr = Tr("terminal-key-history");
    pub const ASK: Tr = Tr("terminal-key-ask");
    pub const NEW_TAB: Tr = Tr("terminal-key-new-tab");
    pub const NEW_WINDOW: Tr = Tr("terminal-key-new-window");
    pub const SIDEBAR: Tr = Tr("terminal-key-sidebar");
    pub const CLEAR: Tr = Tr("terminal-key-clear");
}

#[cfg(feature = "iced")]
pub use styles::*;

#[cfg(feature = "iced")]
mod styles {
    use iced::widget::{button, container};
    use iced::{Background, Border, Theme, border};

    use crate::color::Color;
    use crate::{color, metrics};

    /// The tab bar: the window's body, a line under it.
    pub fn tab_bar(_: &Theme) -> container::Style {
        let p = color::palette();
        container::Style {
            background: Some(Background::Color(p.window.into())),
            ..container::Style::default()
        }
    }

    /// A tab: the primary text when active, the secondary otherwise; the hover's veil.
    pub fn tab(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
        move |_, status| {
            let p = color::palette();
            let veil = match status {
                button::Status::Hovered => Some(p.hover),
                button::Status::Pressed => Some(p.pressed),
                _ => None,
            };
            button::Style {
                background: veil.map(|v| Background::Color(v.into())),
                text_color: if active {
                    p.text_primary.into()
                } else {
                    p.text_secondary.into()
                },
                border: border::rounded(metrics::MENU_ITEM_RADIUS),
                ..button::Style::default()
            }
        }
    }

    /// The green line under the active tab, and its dot.
    pub fn tab_line(_: &Theme) -> container::Style {
        container::Style {
            background: Some(Background::Color(color::palette().accent.into())),
            border: border::rounded(super::TAB_LINE / 2.0),
            ..container::Style::default()
        }
    }

    /// The terminal's background, around the cells.
    pub fn screen(_: &Theme) -> container::Style {
        container::Style {
            background: Some(Background::Color(super::colors().background.into())),
            ..container::Style::default()
        }
    }

    /// The pane that has the keyboard, among several: a ring of the accent.
    pub fn pane(focused: bool) -> impl Fn(&Theme) -> container::Style {
        move |_| {
            let p = color::palette();
            container::Style {
                background: Some(Background::Color(super::colors().background.into())),
                border: Border {
                    color: if focused { p.accent_border } else { p.divider }.into(),
                    width: metrics::BORDER_WIDTH,
                    radius: 0.0.into(),
                },
                ..container::Style::default()
            }
        }
    }

    /// The column of blocks: the terminal's background.
    pub fn body(_: &Theme) -> container::Style {
        container::Style {
            background: Some(Background::Color(super::colors().background.into())),
            ..container::Style::default()
        }
    }

    /// A block: the blocks' card, a thin edge, salmon when its command failed.
    pub fn block(failed: bool) -> impl Fn(&Theme) -> container::Style {
        move |_| {
            let p = color::palette();
            container::Style {
                background: Some(Background::Color(p.terminal_block.into())),
                border: Border {
                    color: if failed {
                        super::FAILED_EDGE
                    } else {
                        p.divider
                    }
                    .into(),
                    width: metrics::BORDER_WIDTH,
                    radius: super::BLOCK_RADIUS.into(),
                },
                ..container::Style::default()
            }
        }
    }

    /// The prompt at the bottom: a block open at its bottom, its edge green.
    pub fn prompt(_: &Theme) -> container::Style {
        let p = color::palette();
        let r = super::BLOCK_RADIUS;
        container::Style {
            background: Some(Background::Color(p.terminal_block.into())),
            border: Border {
                color: super::PROMPT_EDGE.into(),
                width: metrics::BORDER_WIDTH,
                radius: border::Radius {
                    top_left: r,
                    top_right: r,
                    bottom_right: 0.0,
                    bottom_left: 0.0,
                },
            },
            ..container::Style::default()
        }
    }

    /// A segment of a header or of the prompt.
    pub fn pill(pill: super::Pill) -> impl Fn(&Theme) -> container::Style {
        move |_| {
            let (background, text) = pill.colors();
            container::Style {
                background: Some(Background::Color(background.into())),
                text_color: Some(text.into()),
                border: border::rounded(super::PILL_RADIUS),
                ..container::Style::default()
            }
        }
    }

    /// A block's small buttons, the fold's, and the hint to accept a suggestion: a veil.
    pub fn small_button(_: &Theme, status: button::Status) -> button::Style {
        let p = color::palette();
        let veil = match status {
            button::Status::Hovered => p.chip_hover,
            button::Status::Pressed => p.pressed,
            _ => p.neutral_soft,
        };
        button::Style {
            background: Some(Background::Color(veil.into())),
            text_color: p.text_secondary.into(),
            border: border::rounded(super::BLOCK_BUTTON_RADIUS),
            ..button::Style::default()
        }
    }

    pub fn chip(_: &Theme) -> container::Style {
        let p = color::palette();
        container::Style {
            background: Some(Background::Color(p.border.into())),
            text_color: Some(p.text_secondary.into()),
            border: border::rounded(super::CHIP_RADIUS),
            ..container::Style::default()
        }
    }

    /// Sherlock under a failed block: cream, his words in night blue.
    pub fn sherlock(_: &Theme) -> container::Style {
        let p = color::palette();
        container::Style {
            background: Some(Background::Color(p.cream.into())),
            text_color: Some(p.text_on_cream.into()),
            border: border::rounded(super::BLOCK_RADIUS),
            ..container::Style::default()
        }
    }

    /// « Corriger »: night blue on the cream; « Expliquer »: its outline.
    pub fn sherlock_button(primary: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
        move |_, status| {
            let p = color::palette();
            let ink = p.text_on_cream;
            let pressed = matches!(status, button::Status::Hovered | button::Status::Pressed);
            let background = match (primary, pressed) {
                (true, false) => Some(ink),
                (true, true) => Some(ink.mix(p.cream, 0.18)),
                (false, true) => Some(Color { a: 0.08, ..ink }),
                (false, false) => None,
            };
            button::Style {
                background: background.map(|b| Background::Color(b.into())),
                text_color: if primary { p.cream } else { ink }.into(),
                border: Border {
                    color: ink.into(),
                    width: if primary {
                        0.0
                    } else {
                        super::SHERLOCK_BUTTON_BORDER
                    },
                    radius: super::SHERLOCK_BUTTON_RADIUS.into(),
                },
                ..button::Style::default()
            }
        }
    }

    /// The sidebar of the project and the hint bar: the window's body, an edge.
    pub fn sidebar(_: &Theme) -> container::Style {
        let p = color::palette();
        container::Style {
            background: Some(Background::Color(p.window.into())),
            ..container::Style::default()
        }
    }

    /// A recipe's button, and a container's card: a light veil.
    pub fn recipe(_: &Theme, status: button::Status) -> button::Style {
        let p = color::palette();
        let veil = match status {
            button::Status::Hovered => p.chip_hover,
            button::Status::Pressed => p.pressed,
            _ => p.controls,
        };
        button::Style {
            background: Some(Background::Color(veil.into())),
            text_color: p.text_primary.into(),
            border: border::rounded(super::RECIPE_RADIUS),
            ..button::Style::default()
        }
    }

    pub fn container_card(_: &Theme) -> container::Style {
        let p = color::palette();
        container::Style {
            background: Some(Background::Color(p.controls.into())),
            border: border::rounded(super::RECIPE_RADIUS),
            ..container::Style::default()
        }
    }

    /// A round mark: the play of a recipe, the dot of a running container.
    pub fn dot(tint: Color) -> impl Fn(&Theme) -> container::Style {
        move |_| container::Style {
            background: Some(Background::Color(tint.into())),
            border: border::rounded(f32::MAX),
            ..container::Style::default()
        }
    }

    /// « Ouvrir un terminal dedans »: an outlined button.
    pub fn outlined(_: &Theme, status: button::Status) -> button::Style {
        let p = color::palette();
        let veil = match status {
            button::Status::Hovered => Some(p.hover),
            button::Status::Pressed => Some(p.pressed),
            _ => None,
        };
        button::Style {
            background: veil.map(|v| Background::Color(v.into())),
            text_color: p.text_primary.into(),
            border: Border {
                color: p.secondary_border.into(),
                width: metrics::BORDER_WIDTH,
                radius: super::BLOCK_BUTTON_RADIUS.into(),
            },
            ..button::Style::default()
        }
    }

    /// The button that opens a tab.
    pub fn new_tab(_: &Theme, status: button::Status) -> button::Style {
        let p = color::palette();
        let veil = match status {
            button::Status::Hovered => p.chip_hover,
            button::Status::Pressed => p.pressed,
            _ => p.chip,
        };
        button::Style {
            background: Some(Background::Color(veil.into())),
            text_color: p.text_secondary.into(),
            border: border::rounded(super::NEW_TAB_RADIUS),
            ..button::Style::default()
        }
    }

    /// The square of the application in the title bar, as the board's.
    pub fn title_badge(_: &Theme) -> container::Style {
        let p = color::palette();
        container::Style {
            background: Some(Background::Color(p.deepest.into())),
            border: Border {
                color: p.secondary_border.into(),
                width: metrics::BORDER_WIDTH,
                radius: 5.0.into(),
            },
            ..container::Style::default()
        }
    }

    /// A line: under the tab bar, above the hint bar, left of the sidebar.
    pub fn rule(_: &Theme) -> container::Style {
        container::Style {
            background: Some(Background::Color(color::palette().divider.into())),
            ..container::Style::default()
        }
    }

    /// An entry of the palette, chosen or not.
    pub fn palette_item(chosen: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
        move |_, status| {
            let p = color::palette();
            let veil = if chosen {
                Some(p.selected_row)
            } else {
                match status {
                    button::Status::Hovered => Some(p.hover),
                    button::Status::Pressed => Some(p.pressed),
                    _ => None,
                }
            };
            button::Style {
                background: veil.map(|v| Background::Color(v.into())),
                text_color: p.text_primary.into(),
                border: border::rounded(metrics::MENU_ITEM_RADIUS),
                ..button::Style::default()
            }
        }
    }

    /// Sherlock's panel: the side panel's color, a line on its left.
    pub fn panel(_: &Theme) -> container::Style {
        let p = color::palette();
        container::Style {
            background: Some(Background::Color(p.sidebar.into())),
            border: Border {
                color: p.divider.into(),
                width: metrics::BORDER_WIDTH,
                radius: 0.0.into(),
            },
            ..container::Style::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_color_of_text_reads_on_its_background() {
        for colors in [&DARK, &LIGHT] {
            let bg = colors.background;
            assert!(colors.foreground.contrast(bg) >= 7.0);
            // Red to cyan, normal and bright, and the bright white: the texts of the programs.
            for index in (1..=6).chain(9..=15) {
                let contrast = colors.ansi[index].contrast(bg);
                assert!(contrast >= 4.5, "color {index}: {contrast}");
            }
            // The bright black of the comments and suggestions stays readable.
            assert!(colors.ansi[8].contrast(bg) >= 4.5);
            assert!(colors.cursor.contrast(bg) >= 3.0);
            assert!(colors.cursor_text.contrast(colors.cursor) >= 4.5);
            assert!(colors.search_current_text.contrast(colors.search_current) >= 4.5);
        }
    }

    #[test]
    fn the_256_colors_are_xterm_s() {
        assert_eq!(indexed(&DARK, 1), DARK.ansi[1]);
        assert_eq!(indexed(&DARK, 16), Color::rgb(0, 0, 0));
        assert_eq!(indexed(&DARK, 196), Color::rgb(255, 0, 0));
        assert_eq!(indexed(&DARK, 231), Color::rgb(255, 255, 255));
        assert_eq!(indexed(&DARK, 232), Color::rgb(8, 8, 8));
        assert_eq!(indexed(&DARK, 255), Color::rgb(238, 238, 238));
    }

    #[test]
    fn cells_are_whole_pixels() {
        assert_eq!(cell_height(FONT_SIZE), 20.0);
        assert_eq!(cell_height(10.0), 16.0);
    }

    #[test]
    fn the_segments_read_on_their_color() {
        for pill in [
            Pill::Folder,
            Pill::Branch,
            Pill::Toolchain,
            Pill::Containers,
        ] {
            let (background, text) = pill.colors();
            assert!(text.contrast(background) >= 4.5, "{pill:?}");
        }
    }
}
