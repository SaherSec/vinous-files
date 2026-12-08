// SPDX-License-Identifier: GPL-3.0-only

//! Vinous Files: the settings page's model. Every change the page makes is an
//! `Edit` applied by one pure function to the config; the whole configuration
//! (and the saved colour themes) is exported and imported as one RON file;
//! each section can be reset to its defaults, or all of them at once.
//!
//! An import is checked completely before anything changes: a malformed file,
//! one from an unknown version, or one that tries to replace Vinous Grey is
//! rejected with a message, and the current settings stay as they are.

use std::fmt;
use std::num::NonZeroU16;

use serde::{Deserialize, Serialize};

use crate::colours::{ColourTheme, ThemeError, check_name, is_reserved};
use crate::config::{
    AppTheme, ColourChoice, Column, Config, ConfigWarning, Side, SidebarSection, ToolbarItem,
};
use crate::tab::View;

/// Icon sizes, in percent: upstream's zoom range and step.
pub const ICON_SIZE_MIN: u16 = 50;
pub const ICON_SIZE_MAX: u16 = 500;
pub const ICON_SIZE_STEP: u16 = 25;

/// The settings file's format version.
pub const SETTINGS_FILE_VERSION: u32 = 1;
/// A settings file is a few kilobytes; refuse anything far larger.
pub const MAX_IMPORT_BYTES: usize = 1024 * 1024;

#[derive(Serialize)]
struct ExportDoc<'a> {
    version: u32,
    config: &'a Config,
    themes: Vec<&'a ColourTheme>,
}

#[derive(Deserialize)]
struct VersionProbe {
    version: u64,
}

#[derive(Deserialize)]
struct ImportDoc {
    #[allow(dead_code)]
    version: u64,
    config: Config,
    #[serde(default)]
    themes: Vec<ColourTheme>,
}

/// Everything, as one document: `(version: 1, config: (…), themes: […])`.
/// Vinous Grey is built in and never exported; custom context actions
/// (commands) aren't either, since an import never applies them.
pub fn export(cfg: &Config, themes: &[ColourTheme]) -> String {
    let mut cfg = cfg.clone();
    cfg.context_actions.clear();
    let doc = ExportDoc {
        version: SETTINGS_FILE_VERSION,
        config: &cfg,
        themes: themes.iter().filter(|t| !t.is_built_in()).collect(),
    };
    ron::ser::to_string_pretty(&doc, ron::ser::PrettyConfig::default())
        .expect("the configuration always serializes")
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ImportError {
    TooLarge,
    Malformed(String),
    UnknownVersion(u64),
    /// The file has a theme named Vinous Grey.
    ReplacesVinousGrey,
    BadTheme { name: String, error: ThemeError },
    DuplicateTheme(String),
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge => write!(f, "the file is too large to be a settings file"),
            Self::Malformed(err) => write!(f, "not a Vinous Files settings file: {err}"),
            Self::UnknownVersion(v) => write!(
                f,
                "settings file version {v} is not known to this version (it reads version {SETTINGS_FILE_VERSION})"
            ),
            Self::ReplacesVinousGrey => write!(
                f,
                "the file has its own \"Vinous Grey\"; the built-in theme can't be replaced"
            ),
            Self::BadTheme { name, error } => write!(f, "colour theme {name:?}: {error}"),
            Self::DuplicateTheme(name) => write!(f, "colour theme {name:?} is in the file twice"),
        }
    }
}

impl std::error::Error for ImportError {}

/// A checked import, ready to apply.
#[derive(Clone, Debug, PartialEq)]
pub struct Imported {
    pub config: Config,
    pub themes: Vec<ColourTheme>,
    /// Values the file had that this version replaced by their defaults.
    pub warnings: Vec<ConfigWarning>,
}

/// A settings file's text, if it is a regular file of at most `max` bytes.
/// Never more than `max` bytes are read, even if the file grows after the
/// size check or reports no size (as /proc files do).
pub fn read_limited(path: &std::path::Path, max: u64) -> Result<String, String> {
    use std::io::Read;
    let not_settings = || format!("{} is not a settings file", path.display());
    let file = std::fs::File::open(path).map_err(|err| err.to_string())?;
    let meta = file.metadata().map_err(|err| err.to_string())?;
    if !meta.is_file() || meta.len() > max {
        return Err(not_settings());
    }
    let mut text = String::new();
    file.take(max + 1)
        .read_to_string(&mut text)
        .map_err(|err| err.to_string())?;
    if text.len() as u64 > max {
        return Err(not_settings());
    }
    Ok(text)
}

/// Reads a settings file. Nothing is applied here: the caller saves the
/// themes and the config only after this returned `Ok`.
pub fn import(text: &str) -> Result<Imported, ImportError> {
    if text.len() > MAX_IMPORT_BYTES {
        return Err(ImportError::TooLarge);
    }
    let probe: VersionProbe =
        ron::de::from_str(text).map_err(|err| ImportError::Malformed(err.to_string()))?;
    if probe.version != u64::from(SETTINGS_FILE_VERSION) {
        return Err(ImportError::UnknownVersion(probe.version));
    }
    let doc: ImportDoc =
        ron::de::from_str(text).map_err(|err| ImportError::Malformed(err.to_string()))?;
    let mut names: Vec<&str> = Vec::new();
    for theme in &doc.themes {
        if is_reserved(&theme.name) {
            return Err(ImportError::ReplacesVinousGrey);
        }
        let bad = |error| ImportError::BadTheme {
            name: theme.name.clone(),
            error,
        };
        check_name(&theme.name).map_err(bad)?;
        theme.palette.validate().map_err(bad)?;
        if names.iter().any(|n| n.eq_ignore_ascii_case(&theme.name)) {
            return Err(ImportError::DuplicateTheme(theme.name.clone()));
        }
        names.push(&theme.name);
    }
    let mut config = doc.config;
    let warnings = config.validate();
    Ok(Imported {
        config,
        themes: doc.themes,
        warnings,
    })
}

/// The config an import leaves in place: the imported one, except what only
/// this user's own config may hold. Custom context actions are commands the
/// app runs, so a settings file never adds or changes them: the user's own
/// stay. Network favourites mount a URI when clicked, under any name the
/// file gives them, so the same goes for them. The 24-hour clock follows
/// the desktop, per instance.
pub fn apply_import(current: &Config, mut imported: Config) -> Config {
    use crate::config::Favorite;
    imported.context_actions.clone_from(&current.context_actions);
    imported
        .favorites
        .retain(|f| !matches!(f, Favorite::Network { .. }));
    imported.favorites.extend(
        current
            .favorites
            .iter()
            .filter(|f| matches!(f, Favorite::Network { .. }))
            .cloned(),
    );
    imported.tab.military_time = current.tab.military_time;
    imported
}

/// The settings page's sections, each with its own reset.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Section {
    View,
    Columns,
    Sidebar,
    Toolbar,
    Shortcuts,
    Colours,
    Behaviour,
}

pub const SECTIONS: [Section; 7] = [
    Section::View,
    Section::Columns,
    Section::Sidebar,
    Section::Toolbar,
    Section::Shortcuts,
    Section::Colours,
    Section::Behaviour,
];

/// Puts one section's settings back to their defaults.
pub fn reset(cfg: &mut Config, section: Section) {
    let d = Config::default();
    match section {
        Section::View => {
            cfg.tab.view = d.tab.view;
            cfg.tab.icon_sizes = d.tab.icon_sizes;
            cfg.tab.folders_first = d.tab.folders_first;
            cfg.tab.show_hidden = d.tab.show_hidden;
            cfg.show_details = d.show_details;
        }
        Section::Columns => cfg.columns = d.columns,
        Section::Sidebar => cfg.sidebar = d.sidebar,
        Section::Toolbar => cfg.toolbar = d.toolbar,
        Section::Shortcuts => cfg.shortcuts = d.shortcuts,
        Section::Colours => {
            cfg.colours = d.colours;
            cfg.app_theme = d.app_theme;
        }
        Section::Behaviour => {
            cfg.tab.single_click = d.tab.single_click;
            cfg.type_to_search = d.type_to_search;
            cfg.show_recents = d.show_recents;
            cfg.thumb_cfg = d.thumb_cfg;
            cfg.desktop = d.desktop;
            cfg.dialog = d.dialog;
        }
    }
}

/// Every section back to its defaults. The user's own data stays: the
/// sidebar's favourites and the custom context actions.
pub fn reset_all(cfg: &mut Config) {
    for section in SECTIONS {
        reset(cfg, section);
    }
}

/// Earlier or later in a list.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Move {
    Earlier,
    Later,
}

/// One change the settings page makes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Edit {
    View(View),
    /// The icon size of a view, in percent (upstream's zoom: 50–500).
    IconSize(View, u16),
    FoldersFirst(bool),
    ShowHidden(bool),
    ColumnShown(Column, bool),
    ColumnMove(Column, Move),
    ColumnWidth(Column, u16),
    SidebarShown(bool),
    SidebarSide(Side),
    SidebarSectionShown(SidebarSection, bool),
    SidebarSectionMove(SidebarSection, Move),
    ToolbarItemShown(ToolbarItem, bool),
    ToolbarItemMove(ToolbarItem, Move),
    /// An action's keys ("Ctrl+N"); an empty list unbinds it.
    Shortcut(String, Vec<String>),
    /// An action back to its default keys.
    ShortcutDefault(String),
    Colours(ColourChoice),
    /// Upstream's "match desktop / dark / light", used when following the
    /// desktop.
    DesktopTheme(AppTheme),
    SingleClick(bool),
    ShowRecents(bool),
    Reset(Section),
    ResetAll,
}

fn set_shown<T: Copy + PartialEq>(list: &mut Vec<T>, item: T, shown: bool) {
    let at = list.iter().position(|x| *x == item);
    match (shown, at) {
        (true, None) => list.push(item),
        (false, Some(i)) => {
            list.remove(i);
        }
        _ => {}
    }
}

fn move_item<T: Copy + PartialEq>(list: &mut [T], item: T, to: Move) {
    let Some(i) = list.iter().position(|x| *x == item) else {
        return;
    };
    match to {
        Move::Earlier if i > 0 => list.swap(i, i - 1),
        Move::Later if i + 1 < list.len() => list.swap(i, i + 1),
        _ => {}
    }
}

/// Applies one edit, then checks the result as a hand edit would be
/// (`Config::validate`), so the page can't store what a file couldn't.
pub fn apply(cfg: &mut Config, edit: Edit) -> Vec<ConfigWarning> {
    match edit {
        Edit::View(view) => cfg.tab.view = view,
        Edit::IconSize(view, percent) => {
            let size = NonZeroU16::new(percent.clamp(ICON_SIZE_MIN, ICON_SIZE_MAX))
                .expect("the minimum is not zero");
            match view {
                View::List => cfg.tab.icon_sizes.list = size,
                View::Grid => cfg.tab.icon_sizes.grid = size,
            }
        }
        Edit::FoldersFirst(on) => cfg.tab.folders_first = on,
        Edit::ShowHidden(on) => cfg.tab.show_hidden = on,
        Edit::ColumnShown(column, shown) => {
            // The Name column is always shown.
            if column != Column::Name {
                set_shown(&mut cfg.columns.shown, column, shown);
            }
        }
        Edit::ColumnMove(column, to) => move_item(&mut cfg.columns.shown, column, to),
        Edit::ColumnWidth(column, width) => {
            let width = width.clamp(Column::MIN_WIDTH, Column::MAX_WIDTH);
            if width == column.default_width() {
                cfg.columns.widths.remove(&column);
            } else {
                cfg.columns.widths.insert(column, width);
            }
        }
        Edit::SidebarShown(on) => cfg.sidebar.shown = on,
        Edit::SidebarSide(side) => cfg.sidebar.side = side,
        Edit::SidebarSectionShown(section, shown) => {
            set_shown(&mut cfg.sidebar.sections, section, shown);
        }
        Edit::SidebarSectionMove(section, to) => move_item(&mut cfg.sidebar.sections, section, to),
        Edit::ToolbarItemShown(item, shown) => set_shown(&mut cfg.toolbar.items, item, shown),
        Edit::ToolbarItemMove(item, to) => move_item(&mut cfg.toolbar.items, item, to),
        Edit::Shortcut(action, keys) => {
            cfg.shortcuts.0.insert(action, keys);
        }
        Edit::ShortcutDefault(action) => {
            cfg.shortcuts.0.remove(&action);
        }
        Edit::Colours(choice) => cfg.colours = choice,
        Edit::DesktopTheme(theme) => cfg.app_theme = theme,
        Edit::SingleClick(on) => cfg.tab.single_click = on,
        Edit::ShowRecents(on) => cfg.show_recents = on,
        Edit::Reset(section) => reset(cfg, section),
        Edit::ResetAll => reset_all(cfg),
    }
    cfg.validate()
}

/// Every column, shown ones first in their order, then the hidden ones.
pub fn column_rows(cfg: &Config) -> Vec<(Column, bool)> {
    const ALL: [Column; 6] = [
        Column::Name,
        Column::Size,
        Column::Modified,
        Column::Type,
        Column::Permissions,
        Column::Owner,
    ];
    rows(&cfg.columns.shown, &ALL)
}

/// Every sidebar section, shown ones first in their order.
pub fn sidebar_rows(cfg: &Config) -> Vec<(SidebarSection, bool)> {
    const ALL: [SidebarSection; 5] = [
        SidebarSection::Recents,
        SidebarSection::Favorites,
        SidebarSection::Trash,
        SidebarSection::Network,
        SidebarSection::Drives,
    ];
    rows(&cfg.sidebar.sections, &ALL)
}

/// Every toolbar item, shown ones first in their order.
pub fn toolbar_rows(cfg: &Config) -> Vec<(ToolbarItem, bool)> {
    const ALL: [ToolbarItem; 10] = [
        ToolbarItem::Menu,
        ToolbarItem::Back,
        ToolbarItem::Forward,
        ToolbarItem::Up,
        ToolbarItem::Reload,
        ToolbarItem::NewFolder,
        ToolbarItem::ViewToggle,
        ToolbarItem::ShowHidden,
        ToolbarItem::Spacer,
        ToolbarItem::Search,
    ];
    rows(&cfg.toolbar.items, &ALL)
}

fn rows<T: Copy + PartialEq>(shown: &[T], all: &[T]) -> Vec<(T, bool)> {
    shown
        .iter()
        .map(|x| (*x, true))
        .chain(all.iter().filter(|x| !shown.contains(x)).map(|x| (*x, false)))
        .collect()
}

/// Reads the shortcut field's text ("Ctrl+N, F6"): each key checked; an empty
/// field unbinds. The keys come back written the canonical way.
pub fn parse_shortcut_field(text: &str) -> Result<Vec<String>, String> {
    let mut keys = Vec::new();
    for part in text.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        match crate::key_bind::parse_key_bind(part) {
            Some(bind) => keys.push(crate::key_bind::format_key_bind(&bind)),
            None => return Err(part.to_string()),
        }
    }
    Ok(keys)
}

#[cfg(test)]
#[path = "settings_page_tests.rs"]
mod tests;
