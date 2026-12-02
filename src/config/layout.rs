// SPDX-License-Identifier: GPL-3.0-only
//! Vinous Files: the layout and behaviour settings that COSMIC Files keeps
//! fixed (columns, sidebar, toolbar, shortcuts, colours). Every default is
//! COSMIC Files 1.11's own behaviour. Values a user edits by hand are
//! checked by `Config::validate`: an invalid value falls back to its
//! default alone, with a warning, and never stops the app from starting.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// A list view column. `Name` is always shown and fills the free width.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub enum Column {
    Name,
    Size,
    Modified,
    Type,
    Permissions,
    Owner,
    /// Any name this version doesn't know (a hand edit, a newer config).
    #[serde(other)]
    Unknown,
}

impl Column {
    /// Narrowest and widest a column may be, in logical pixels.
    pub const MIN_WIDTH: u16 = 40;
    pub const MAX_WIDTH: u16 = 1000;

    pub const fn default_width(self) -> u16 {
        match self {
            Self::Name => 300,
            Self::Modified => 200,
            Self::Size => 100,
            Self::Type => 160,
            Self::Permissions | Self::Owner => 110,
            Self::Unknown => 100,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct Columns {
    /// Shown columns, in order.
    pub shown: Vec<Column>,
    /// Widths set by the user; a column not listed has its default width.
    pub widths: BTreeMap<Column, u16>,
}

impl Default for Columns {
    fn default() -> Self {
        Self {
            shown: vec![Column::Name, Column::Modified, Column::Size],
            widths: BTreeMap::new(),
        }
    }
}

impl Columns {
    pub fn width(&self, column: Column) -> u16 {
        self.widths
            .get(&column)
            .copied()
            .unwrap_or_else(|| column.default_width())
    }

    fn validate(&mut self, warnings: &mut Vec<ConfigWarning>) {
        let mut seen = Vec::with_capacity(self.shown.len() + 1);
        for column in std::mem::take(&mut self.shown) {
            if column == Column::Unknown {
                warnings.push(ConfigWarning::Unknown("columns.shown"));
            } else if seen.contains(&column) {
                warnings.push(ConfigWarning::Duplicate("columns.shown"));
            } else {
                seen.push(column);
            }
        }
        if !seen.contains(&Column::Name) {
            warnings.push(ConfigWarning::NameColumnAdded);
            seen.insert(0, Column::Name);
        }
        self.shown = seen;
        self.widths.retain(|column, width| {
            if *column == Column::Unknown {
                warnings.push(ConfigWarning::Unknown("columns.widths"));
                false
            } else if !(Column::MIN_WIDTH..=Column::MAX_WIDTH).contains(width) {
                warnings.push(ConfigWarning::BadWidth {
                    column: *column,
                    width: *width,
                });
                false
            } else {
                true
            }
        });
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum Side {
    #[default]
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum SidebarSection {
    Recents,
    /// The favourites (Home, Documents, … and the user's own).
    Favorites,
    Trash,
    Network,
    /// Mounted drives.
    Drives,
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct Sidebar {
    pub shown: bool,
    pub side: Side,
    /// Shown sections, in order.
    pub sections: Vec<SidebarSection>,
}

impl Default for Sidebar {
    fn default() -> Self {
        Self {
            shown: true,
            side: Side::Left,
            sections: vec![
                SidebarSection::Recents,
                SidebarSection::Favorites,
                SidebarSection::Trash,
                SidebarSection::Network,
                SidebarSection::Drives,
            ],
        }
    }
}

impl Sidebar {
    fn validate(&mut self, warnings: &mut Vec<ConfigWarning>) {
        dedup_known(
            &mut self.sections,
            SidebarSection::Unknown,
            "sidebar.sections",
            warnings,
        );
    }
}

/// An item of the header bar. Items before the first `Spacer` are at its
/// start, the rest at its end.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum ToolbarItem {
    Menu,
    Search,
    Back,
    Forward,
    Up,
    NewFolder,
    /// List / grid.
    ViewToggle,
    ShowHidden,
    Reload,
    Spacer,
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct Toolbar {
    pub items: Vec<ToolbarItem>,
}

impl Default for Toolbar {
    fn default() -> Self {
        Self {
            items: vec![ToolbarItem::Menu, ToolbarItem::Spacer, ToolbarItem::Search],
        }
    }
}

impl Toolbar {
    fn validate(&mut self, warnings: &mut Vec<ConfigWarning>) {
        // (A second Spacer is a repeat: only the first one is kept.)
        dedup_known(&mut self.items, ToolbarItem::Unknown, "toolbar.items", warnings);
    }
}

/// Shortcuts the user changed: action name (as in `key_bind::ACTIONS`) to
/// its keys, written like "Ctrl+Shift+N". An action not listed keeps its
/// default keys; an empty list unbinds it. Stored as text so a hand edit
/// stays readable and one bad entry is dropped alone.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(transparent)]
pub struct Shortcuts(pub BTreeMap<String, Vec<String>>);

impl Shortcuts {
    fn validate(&mut self, warnings: &mut Vec<ConfigWarning>) {
        self.0.retain(|action, keys| {
            if crate::key_bind::action_from_name(action).is_none() {
                warnings.push(ConfigWarning::UnknownAction(action.clone()));
                return false;
            }
            keys.retain(|key| {
                let ok = crate::key_bind::parse_key_bind(key).is_some();
                if !ok {
                    warnings.push(ConfigWarning::BadKey {
                        action: action.clone(),
                        key: key.clone(),
                    });
                }
                ok
            });
            true
        });
    }
}

/// The app's colours: a colour theme by name (Vinous Grey, built in, by
/// default, whatever the desktop's theme), or the desktop's own theme.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum ColourChoice {
    FollowDesktop,
    Theme(String),
}

impl Default for ColourChoice {
    fn default() -> Self {
        Self::Theme(crate::colours::VINOUS_GREY.to_string())
    }
}

impl ColourChoice {
    fn validate(&mut self, warnings: &mut Vec<ConfigWarning>) {
        if matches!(self, Self::Theme(name) if name.trim().is_empty()) {
            warnings.push(ConfigWarning::Unknown("colours"));
            *self = Self::default();
        }
    }
}

/// What `Config::validate` changed, for the log (and the settings page).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ConfigWarning {
    /// A value this version doesn't know, in the named setting.
    Unknown(&'static str),
    /// A value listed twice in the named setting (the first is kept).
    Duplicate(&'static str),
    /// The Name column can't be hidden.
    NameColumnAdded,
    BadWidth { column: Column, width: u16 },
    UnknownAction(String),
    BadKey { action: String, key: String },
}

/// Drops unknown values and repeats from a list, keeping the order.
fn dedup_known<T: Copy + PartialEq>(
    list: &mut Vec<T>,
    unknown: T,
    setting: &'static str,
    warnings: &mut Vec<ConfigWarning>,
) {
    let mut kept: Vec<T> = Vec::with_capacity(list.len());
    for item in list.drain(..) {
        if item == unknown {
            warnings.push(ConfigWarning::Unknown(setting));
        } else if kept.contains(&item) {
            warnings.push(ConfigWarning::Duplicate(setting));
        } else {
            kept.push(item);
        }
    }
    *list = kept;
}

impl crate::config::Config {
    /// Replaces each invalid value with its default and says what changed.
    pub fn validate(&mut self) -> Vec<ConfigWarning> {
        let mut warnings = Vec::new();
        self.columns.validate(&mut warnings);
        self.sidebar.validate(&mut warnings);
        self.toolbar.validate(&mut warnings);
        self.shortcuts.validate(&mut warnings);
        self.colours.validate(&mut warnings);
        warnings
    }
}

#[cfg(test)]
#[path = "layout_tests.rs"]
mod tests;
