use cosmic::iced::core::keyboard::key::Named;
use cosmic::iced::keyboard::Key;
use cosmic::widget::menu::key_bind::{KeyBind, Modifier};
use std::collections::HashMap;

use crate::app::Action;
use crate::config::Shortcuts;
use crate::tab;

/// The shortcuts: the user's (from the config) first, then COSMIC Files'
/// defaults for every action the user didn't rebind. Where two actions
/// share a key, the first one wins (see `conflicts`).
pub fn key_binds(mode: &tab::Mode, cfg: &Shortcuts) -> HashMap<KeyBind, Action> {
    let mut binds = HashMap::new();
    for (key, action) in bind_list(mode, cfg) {
        binds.entry(key).or_insert(action);
    }
    binds
}

/// Keys bound to more than one action, with the actions in order (the
/// first is the one the key runs).
pub fn conflicts(mode: &tab::Mode, cfg: &Shortcuts) -> Vec<(KeyBind, Vec<Action>)> {
    let mut by_key: Vec<(KeyBind, Vec<Action>)> = Vec::new();
    for (key, action) in bind_list(mode, cfg) {
        match by_key.iter_mut().find(|(k, _)| *k == key) {
            Some((_, actions)) => {
                if !actions.contains(&action) {
                    actions.push(action);
                }
            }
            None => by_key.push((key, vec![action])),
        }
    }
    by_key.retain(|(_, actions)| actions.len() > 1);
    by_key
}

/// Every (key, action) pair in priority order: the user's bindings, then
/// the defaults of the actions they didn't rebind. A user binding applies
/// in the app, and elsewhere (the desktop) only to actions bound there by
/// default. Unknown actions and keys are skipped (`Config::validate` warns).
fn bind_list(mode: &tab::Mode, cfg: &Shortcuts) -> Vec<(KeyBind, Action)> {
    let defaults = default_binds(mode);
    let mut rebound = Vec::new();
    let mut list = Vec::new();
    for (name, keys) in &cfg.0 {
        let Some(action) = action_from_name(name) else {
            continue;
        };
        if !matches!(mode, tab::Mode::App) && !defaults.iter().any(|(_, a)| *a == action) {
            continue;
        }
        rebound.push(action);
        list.extend(keys.iter().filter_map(|k| parse_key_bind(k)).map(|k| (k, action)));
    }
    list.extend(defaults.into_iter().filter(|(_, a)| !rebound.contains(a)));
    list
}

/// COSMIC Files 1.11's shortcuts, in its order.
pub fn default_binds(mode: &tab::Mode) -> Vec<(KeyBind, Action)> {
    let mut key_binds = Vec::new();

    macro_rules! bind {
        ([$($modifier:ident),* $(,)?], $key:expr, $action:ident) => {{
            key_binds.push((
                KeyBind {
                    modifiers: vec![$(Modifier::$modifier),*],
                    key: $key,
                },
                Action::$action,
            ));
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

/// Writes a key the way `parse_key_bind` reads it ("Ctrl+Shift+N", "Left").
pub fn format_key_bind(bind: &KeyBind) -> String {
    let mut out = String::new();
    for m in &bind.modifiers {
        out.push_str(match m {
            Modifier::Ctrl => "Ctrl+",
            Modifier::Shift => "Shift+",
            Modifier::Alt => "Alt+",
            Modifier::Super => "Super+",
        });
    }
    match &bind.key {
        Key::Character(c) if c.as_str() == " " => out.push_str("Space"),
        Key::Character(c) => out.push_str(&c.to_uppercase()),
        Key::Named(named) => match NAMED_KEYS.iter().find(|(_, n)| n == named) {
            Some((name, _)) => out.push_str(name),
            None => out.push_str(&format!("{named:?}")),
        },
        other => out.push_str(&format!("{other:?}")),
    }
    out
}

/// The keys an action runs from in this mode, in order: the user's, or its
/// defaults when not rebound.
pub fn keys_for(mode: &tab::Mode, cfg: &Shortcuts, action: Action) -> Vec<KeyBind> {
    bind_list(mode, cfg)
        .into_iter()
        .filter(|(_, a)| *a == action)
        .map(|(k, _)| k)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_text_round_trips() {
        for mode in [tab::Mode::App, tab::Mode::Desktop] {
            for (bind, action) in default_binds(&mode) {
                let text = format_key_bind(&bind);
                assert_eq!(parse_key_bind(&text), Some(bind.clone()), "{action:?}: {text}");
            }
        }
        assert_eq!(format_key_bind(&kb("ctrl+shift+n")), "Ctrl+Shift+N");
        assert_eq!(format_key_bind(&kb("Ctrl++")), "Ctrl++");
        assert_eq!(format_key_bind(&kb("ctrl+space")), "Ctrl+Space");
        assert_eq!(format_key_bind(&kb("alt+LEFT")), "Alt+Left");
        let cfg = shortcuts(&[("Rename", &["F6", "Ctrl+R"])]);
        assert_eq!(
            keys_for(&tab::Mode::App, &cfg, Action::Rename),
            vec![kb("F6"), kb("Ctrl+R")]
        );
        assert_eq!(
            keys_for(&tab::Mode::App, &Shortcuts::default(), Action::Rename),
            vec![kb("F2")]
        );
    }

    fn kb(text: &str) -> KeyBind {
        parse_key_bind(text).unwrap()
    }

    fn shortcuts(pairs: &[(&str, &[&str])]) -> Shortcuts {
        Shortcuts(
            pairs
                .iter()
                .map(|(a, keys)| (a.to_string(), keys.iter().map(|k| k.to_string()).collect()))
                .collect(),
        )
    }

    #[test]
    fn default_binds_equal_upstream() {
        for mode in [tab::Mode::App, tab::Mode::Desktop] {
            // Upstream built a HashMap from the same list.
            let upstream: HashMap<KeyBind, Action> = default_binds(&mode).into_iter().collect();
            assert_eq!(key_binds(&mode, &Shortcuts::default()), upstream);
            assert!(conflicts(&mode, &Shortcuts::default()).is_empty());
        }
        let app = key_binds(&tab::Mode::App, &Shortcuts::default());
        assert_eq!(app.len(), 52);
        assert_eq!(app[&kb("Ctrl+N")], Action::WindowNew);
        assert_eq!(app[&kb("Ctrl+Shift+N")], Action::NewFolder);
        assert_eq!(app[&kb("F2")], Action::Rename);
        assert_eq!(app[&kb("Alt+Left")], Action::HistoryPrevious);
        assert_eq!(app[&kb("Ctrl+Space")], Action::Preview);
        assert_eq!(app[&kb("Ctrl++")], Action::ZoomIn);
    }

    #[test]
    fn rebound_action_uses_new_key() {
        let cfg = shortcuts(&[("Rename", &["F6"]), ("TabNew", &[])]);
        let binds = key_binds(&tab::Mode::App, &cfg);
        assert_eq!(binds[&kb("F6")], Action::Rename);
        // The old key is free, and an empty list unbinds the action.
        assert!(!binds.contains_key(&kb("F2")));
        assert!(!binds.values().any(|a| *a == Action::TabNew));
        assert_eq!(binds.len(), 52 - 1);
    }

    #[test]
    fn conflict_reported_and_first_wins() {
        // Ctrl+N is New window by default; the user's binding comes first.
        let cfg = shortcuts(&[("NewFolder", &["Ctrl+N"])]);
        let binds = key_binds(&tab::Mode::App, &cfg);
        assert_eq!(binds[&kb("Ctrl+N")], Action::NewFolder);
        assert_eq!(
            conflicts(&tab::Mode::App, &cfg),
            vec![(kb("Ctrl+N"), vec![Action::NewFolder, Action::WindowNew])]
        );
        // Unknown actions and bad keys are ignored here (validate warns).
        let cfg = shortcuts(&[("Teleport", &["Ctrl+T"]), ("Rename", &["Hyper+X"])]);
        let binds = key_binds(&tab::Mode::App, &cfg);
        assert_eq!(binds[&kb("Ctrl+T")], Action::TabNew);
    }
}
