use cosmic::iced::core::keyboard::key::Named;
use cosmic::iced::keyboard::Key;
use cosmic::widget::menu::key_bind::{KeyBind, Modifier};
use std::collections::HashMap;

use crate::app::Action;
use crate::tab;

//TODO: load from config
pub fn key_binds(mode: &tab::Mode) -> HashMap<KeyBind, Action> {
    let mut key_binds = HashMap::new();

    macro_rules! bind {
        ([$($modifier:ident),* $(,)?], $key:expr, $action:ident) => {{
            key_binds.insert(
                KeyBind {
                    modifiers: vec![$(Modifier::$modifier),*],
                    key: $key,
                },
                Action::$action,
            );
        }};
    }

    // Common keys
    bind!([], Key::Named(Named::ArrowDown), ItemDown);
    bind!([], Key::Named(Named::ArrowLeft), ItemLeft);
    bind!([], Key::Named(Named::ArrowRight), ItemRight);
    bind!([], Key::Named(Named::ArrowUp), ItemUp);
    bind!([], Key::Named(Named::F5), Reload);
    bind!([], Key::Named(Named::Home), SelectFirst);
    bind!([], Key::Named(Named::End), SelectLast);
    bind!([], Key::Named(Named::PageDown), ItemPageDown);
    bind!([], Key::Named(Named::PageUp), ItemPageUp);
    bind!([Shift], Key::Named(Named::ArrowDown), ItemDown);
    bind!([Shift], Key::Named(Named::ArrowLeft), ItemLeft);
    bind!([Shift], Key::Named(Named::ArrowRight), ItemRight);
    bind!([Shift], Key::Named(Named::ArrowUp), ItemUp);
    bind!([Shift], Key::Named(Named::Home), SelectFirst);
    bind!([Shift], Key::Named(Named::End), SelectLast);
    bind!([Shift], Key::Named(Named::PageDown), ItemPageDown);
    bind!([Shift], Key::Named(Named::PageUp), ItemPageUp);
    bind!([Ctrl, Shift], Key::Character("n".into()), NewFolder);
    bind!([], Key::Named(Named::Enter), Open);
    bind!([Ctrl], Key::Character(" ".into()), Preview);
    bind!([], Key::Character(" ".into()), Gallery);

    bind!([Ctrl], Key::Character("h".into()), ToggleShowHidden);
    bind!([Ctrl], Key::Character("a".into()), SelectAll);
    bind!([Ctrl], Key::Character("=".into()), ZoomIn);
    bind!([Ctrl], Key::Character("+".into()), ZoomIn);
    bind!([Ctrl], Key::Character("0".into()), ZoomDefault);
    bind!([Ctrl], Key::Character("-".into()), ZoomOut);
    // Switch view
    bind!([Ctrl], Key::Character("1".into()), TabViewList);
    bind!([Ctrl], Key::Character("2".into()), TabViewGrid);

    // App-only keys
    if matches!(mode, tab::Mode::App) {
        bind!([Ctrl], Key::Character("d".into()), AddToSidebar);
        bind!([Ctrl], Key::Named(Named::Enter), OpenInNewTab);
        bind!([Ctrl], Key::Character(",".into()), Settings);
        bind!([Ctrl], Key::Character("w".into()), TabClose);
        bind!([Ctrl], Key::Character("t".into()), TabNew);
        bind!([Ctrl], Key::Named(Named::Tab), TabNext);
        bind!([Ctrl, Shift], Key::Named(Named::Tab), TabPrev);
        bind!([Ctrl], Key::Character("q".into()), WindowClose);
        bind!([Ctrl], Key::Character("n".into()), WindowNew);
    }

    // App and desktop only keys
    if matches!(mode, tab::Mode::App | tab::Mode::Desktop) {
        bind!([Ctrl], Key::Character("c".into()), Copy);
        bind!([Ctrl, Shift], Key::Character("c".into()), CopyPath);
        bind!([Ctrl], Key::Character("x".into()), Cut);
        bind!([], Key::Named(Named::Delete), Delete);
        bind!([Shift], Key::Named(Named::Delete), PermanentlyDelete);
        bind!([Shift], Key::Named(Named::Enter), OpenInNewWindow);
        bind!([Ctrl], Key::Character("v".into()), Paste);
        bind!([], Key::Named(Named::F2), Rename);
    }

    // App and dialog only keys
    if matches!(mode, tab::Mode::App | tab::Mode::Dialog(_)) {
        bind!([Ctrl], Key::Character("l".into()), EditLocation);
        bind!([Alt], Key::Named(Named::ArrowRight), HistoryNext);
        bind!([Alt], Key::Named(Named::ArrowLeft), HistoryPrevious);
        bind!([], Key::Named(Named::Backspace), HistoryPrevious);
        bind!([Alt], Key::Named(Named::ArrowUp), LocationUp);
        bind!([Ctrl], Key::Character("f".into()), SearchActivate);
    }

    key_binds
}

// Vinous Files: names for the actions a user can rebind, and key strings.

macro_rules! actions {
    ($($name:ident),* $(,)?) => {
        /// Every action a shortcut can run, by the name the config uses.
        pub const ACTIONS: &[(&str, Action)] = &[$((stringify!($name), Action::$name)),*];
    };
}

// The actions without data (the ones with data, like a context action's
// index, have no fixed meaning to bind a key to).
actions!(
    About, AddToSidebar, Compress, Copy, CopyPath, CopyTo, Cut,
    CosmicSettingsDesktop, CosmicSettingsDisplays, CosmicSettingsWallpaper,
    DesktopViewOptions, Delete, EditHistory, EditLocation, Eject, EmptyTrash,
    ExtractHere, ExtractTo, Gallery, HistoryNext, HistoryPrevious, ItemDown,
    ItemLeft, ItemPageDown, ItemPageUp, ItemRight, ItemUp, LocationUp, MoveTo,
    NewFile, NewFolder, Open, OpenInNewTab, OpenInNewWindow, OpenItemLocation,
    OpenTerminal, OpenWith, Paste, PermanentlyDelete, Preview, Reload,
    RemoveFromRecents, Rename, RestoreFromTrash, SearchActivate, SelectFirst,
    SelectLast, SelectAll, Settings, TabClose, TabNew, TabNext, TabPrev,
    TabViewGrid, TabViewList, ToggleFoldersFirst, ToggleShowHidden,
    WindowClose, WindowNew, ZoomDefault, ZoomIn, ZoomOut, Recents,
);

pub fn action_from_name(name: &str) -> Option<Action> {
    ACTIONS.iter().find(|(n, _)| *n == name).map(|(_, a)| *a)
}

/// Named keys, as written in the config ("Ctrl+Shift+N", "Alt+Left", "F2").
const NAMED_KEYS: &[(&str, Named)] = &[
    ("Left", Named::ArrowLeft),
    ("Right", Named::ArrowRight),
    ("Up", Named::ArrowUp),
    ("Down", Named::ArrowDown),
    ("Enter", Named::Enter),
    ("Return", Named::Enter),
    ("Tab", Named::Tab),
    ("Delete", Named::Delete),
    ("Backspace", Named::Backspace),
    ("Insert", Named::Insert),
    ("Home", Named::Home),
    ("End", Named::End),
    ("PageUp", Named::PageUp),
    ("PageDown", Named::PageDown),
    ("Escape", Named::Escape),
    ("F1", Named::F1),
    ("F2", Named::F2),
    ("F3", Named::F3),
    ("F4", Named::F4),
    ("F5", Named::F5),
    ("F6", Named::F6),
    ("F7", Named::F7),
    ("F8", Named::F8),
    ("F9", Named::F9),
    ("F10", Named::F10),
    ("F11", Named::F11),
    ("F12", Named::F12),
];

/// Parses "Ctrl+Shift+N", "Alt+Left", "Ctrl+Space", "Ctrl++" (case doesn't
/// matter for modifiers and named keys; a letter is stored lower case, as
/// the built-in bindings are).
pub fn parse_key_bind(text: &str) -> Option<KeyBind> {
    let text = text.trim();
    let (mods, key) = if let Some(rest) = text.strip_suffix("++") {
        (rest, "+")
    } else if text == "+" {
        ("", "+")
    } else {
        match text.rsplit_once('+') {
            Some((mods, key)) => (mods, key),
            None => ("", text),
        }
    };
    if key.is_empty() {
        return None;
    }
    let mut modifiers = Vec::new();
    if !mods.is_empty() {
        for m in mods.split('+') {
            let m = match m.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => Modifier::Ctrl,
                "shift" => Modifier::Shift,
                "alt" => Modifier::Alt,
                "super" | "meta" => Modifier::Super,
                _ => return None,
            };
            if modifiers.contains(&m) {
                return None;
            }
            modifiers.push(m);
        }
    }
    let key = if key.eq_ignore_ascii_case("space") {
        Key::Character(" ".into())
    } else if let Some((_, named)) = NAMED_KEYS.iter().find(|(n, _)| n.eq_ignore_ascii_case(key)) {
        Key::Named(*named)
    } else if key.chars().count() == 1 {
        Key::Character(key.to_lowercase().into())
    } else {
        return None;
    };
    Some(KeyBind { modifiers, key })
}
