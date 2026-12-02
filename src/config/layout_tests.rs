// SPDX-License-Identifier: GPL-3.0-only
// Vinous Files: tests of the configuration model (Phase 5, Task 7).

use super::*;
use crate::config::Config;

#[test]
fn defaults_match_upstream_layout() {
    let c = Config::default();
    // COSMIC Files' list view: Name (fills), Modified (200), Size (100).
    assert_eq!(c.columns.shown, vec![Column::Name, Column::Modified, Column::Size]);
    assert_eq!(c.columns.width(Column::Modified), 200);
    assert_eq!(c.columns.width(Column::Size), 100);
    // Its sidebar: on the left, Recents, the favourites, Trash, Networks, drives.
    assert!(c.sidebar.shown);
    assert_eq!(c.sidebar.side, Side::Left);
    assert_eq!(
        c.sidebar.sections,
        vec![
            SidebarSection::Recents,
            SidebarSection::Favorites,
            SidebarSection::Trash,
            SidebarSection::Network,
            SidebarSection::Drives,
        ]
    );
    // Its header: the menu at the start, search at the end.
    assert_eq!(
        c.toolbar.items,
        vec![ToolbarItem::Menu, ToolbarItem::Spacer, ToolbarItem::Search]
    );
    // No shortcut changed; the colours are Vinous Grey (Task 10).
    assert!(c.shortcuts.0.is_empty());
    assert_eq!(
        c.colours,
        ColourChoice::Theme(crate::colours::VINOUS_GREY.to_string())
    );
    let mut c2 = c.clone();
    assert!(c2.validate().is_empty());
    assert_eq!(c2, c);
}

#[test]
fn round_trip_every_field() {
    let mut c = Config::default();
    c.columns = Columns {
        shown: vec![Column::Name, Column::Type, Column::Size, Column::Owner],
        widths: [(Column::Type, 150), (Column::Owner, 90)].into_iter().collect(),
    };
    c.sidebar = Sidebar {
        shown: false,
        side: Side::Right,
        sections: vec![SidebarSection::Favorites, SidebarSection::Drives],
    };
    c.toolbar = Toolbar {
        items: vec![
            ToolbarItem::Back,
            ToolbarItem::Forward,
            ToolbarItem::Up,
            ToolbarItem::Menu,
            ToolbarItem::Spacer,
            ToolbarItem::NewFolder,
            ToolbarItem::ViewToggle,
            ToolbarItem::ShowHidden,
            ToolbarItem::Reload,
            ToolbarItem::Search,
        ],
    };
    c.shortcuts = Shortcuts(
        [
            ("NewFolder".to_string(), vec!["Ctrl+N".to_string()]),
            ("WindowNew".to_string(), vec![]),
        ]
        .into_iter()
        .collect(),
    );
    c.colours = ColourChoice::Theme("Nebula".to_string());
    // cosmic-config stores each field as RON.
    let text = ron::ser::to_string(&c).unwrap();
    let back: Config = ron::de::from_str(&text).unwrap();
    assert_eq!(back, c);
    let mut v = back.clone();
    assert!(v.validate().is_empty(), "{:?}", v.validate());
}

#[test]
fn invalid_column_width_falls_back() {
    let mut c = Config::default();
    c.columns.widths.insert(Column::Size, 5);
    c.columns.widths.insert(Column::Modified, 9000);
    c.columns.widths.insert(Column::Type, 150);
    let warnings = c.validate();
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert_eq!(c.columns.width(Column::Size), 100);
    assert_eq!(c.columns.width(Column::Modified), 200);
    assert_eq!(c.columns.width(Column::Type), 150);
}

#[test]
fn name_column_always_shown_and_no_duplicates() {
    let mut c = Config::default();
    c.columns.shown = vec![Column::Size, Column::Size, Column::Modified];
    let warnings = c.validate();
    assert!(!warnings.is_empty());
    assert_eq!(c.columns.shown, vec![Column::Name, Column::Size, Column::Modified]);
}

#[test]
fn unknown_action_in_shortcuts_dropped_with_warning() {
    let mut c = Config::default();
    c.shortcuts = Shortcuts(
        [
            ("NewFolder".to_string(), vec!["Ctrl+N".to_string()]),
            ("LaunchRockets".to_string(), vec!["Ctrl+R".to_string()]),
            ("Rename".to_string(), vec!["F2".to_string(), "Ctrl+Hyper+?".to_string()]),
        ]
        .into_iter()
        .collect(),
    );
    let warnings = c.validate();
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(warnings.iter().any(|w| matches!(w, ConfigWarning::UnknownAction(a) if a == "LaunchRockets")));
    assert!(warnings.iter().any(|w| matches!(w, ConfigWarning::BadKey { action, key } if action == "Rename" && key == "Ctrl+Hyper+?")));
    assert_eq!(c.shortcuts.0.len(), 2);
    assert_eq!(c.shortcuts.0["Rename"], vec!["F2".to_string()]);
}

#[test]
fn unknown_values_in_lists_dropped_alone() {
    // A hand-edited sidebar, toolbar and column list, each with one unknown
    // value: it reads, and validate drops only that value, with a warning.
    let mut c = Config::default();
    c.sidebar = ron::de::from_str("(shown: true, side: Left, sections: [Recents, Bogus, Trash])").unwrap();
    c.toolbar = ron::de::from_str("(items: [Menu, Teleport, Search])").unwrap();
    c.columns = ron::de::from_str("(shown: [Name, Colour, Size], widths: {})").unwrap();
    let warnings = c.validate();
    assert_eq!(warnings.len(), 3, "{warnings:?}");
    assert_eq!(c.sidebar.sections, vec![SidebarSection::Recents, SidebarSection::Trash]);
    assert_eq!(c.toolbar.items, vec![ToolbarItem::Menu, ToolbarItem::Search]);
    assert_eq!(c.columns.shown, vec![Column::Name, Column::Size]);
}

#[test]
fn key_strings_parse() {
    use crate::key_bind::parse_key_bind;
    assert!(parse_key_bind("Ctrl+Shift+N").is_some());
    assert!(parse_key_bind("F2").is_some());
    assert!(parse_key_bind("Alt+Left").is_some());
    assert!(parse_key_bind("Ctrl+Space").is_some());
    assert!(parse_key_bind("Ctrl+").is_none());
    assert!(parse_key_bind("Hyper+x").is_none());
    assert!(parse_key_bind("").is_none());
}

#[test]
fn shortcuts_hand_edit_is_a_plain_map() {
    // What a person writes into `v1/shortcuts` (and what the files VM test
    // writes): a plain map, no newtype parentheses.
    let text = r#"{"WindowNew": ["F6"], "TabNew": []}"#;
    let s: Shortcuts = ron::de::from_str(text).unwrap();
    assert_eq!(s.0["WindowNew"], vec!["F6".to_string()]);
    assert!(s.0["TabNew"].is_empty());
    // And it is stored that way.
    let back = ron::ser::to_string(&s).unwrap();
    assert!(back.starts_with('{'), "{back}");
}
