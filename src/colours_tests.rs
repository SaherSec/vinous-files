// SPDX-License-Identifier: GPL-3.0-only

use super::*;
use crate::config::{AppTheme, ColourChoice, Config};

fn store() -> (tempfile::TempDir, ThemeStore) {
    let dir = tempfile::tempdir().unwrap();
    let store = ThemeStore::new(dir.path().join("themes"));
    (dir, store)
}

fn bg_hex(theme: &cosmic::Theme) -> String {
    let c: cosmic::cosmic_theme::palette::Srgba<u8> = theme.cosmic().bg_color().into_format();
    format!("#{:02x}{:02x}{:02x}", c.red, c.green, c.blue)
}

fn desert() -> ColourTheme {
    let mut t = ColourTheme::vinous_grey();
    t.name = "Desert Night".to_string();
    t.palette.background = "#1e1b18".to_string();
    t.palette.accent = "#c08a3e".to_string();
    t
}

#[test]
fn vinous_grey_is_default() {
    let c = Config::default();
    assert_eq!(c.colours, ColourChoice::Theme(VINOUS_GREY.to_string()));
    // Whatever the desktop's own choice is, the app draws Vinous Grey.
    let (_dir, store) = store();
    for desktop in [AppTheme::System, AppTheme::Dark, AppTheme::Light] {
        let (theme, err) = app_theme(&c.colours, desktop, Some(&store));
        assert_eq!(err, None);
        assert_eq!(bg_hex(&theme), "#232629");
        assert_eq!(theme.cosmic().name, VINOUS_GREY);
    }
    // The palette is Vinous OS's (assets/palette.tsv).
    let p = ColourTheme::vinous_grey().palette;
    assert_eq!(
        PALETTE_FIELDS.map(|f| p.get(f).unwrap().to_string()),
        [
            "#232629", "#2b2f33", "#33383d", "#c8ccd0", "#a02f46", "#7fa88a", "#c4a96b",
            "#c27a7a"
        ]
    );
    assert!(ColourTheme::vinous_grey().dark);
    // A blank theme name in a hand-edited config goes back to the default.
    let mut bad = Config::default();
    bad.colours = ColourChoice::Theme("  ".to_string());
    assert!(!bad.validate().is_empty());
    assert_eq!(bad.colours, ColourChoice::Theme(VINOUS_GREY.to_string()));
}

#[test]
fn vinous_grey_cannot_be_deleted_or_overwritten() {
    let (_dir, store) = store();
    assert_eq!(store.delete(VINOUS_GREY), Err(ThemeError::BuiltIn));
    assert_eq!(store.delete(" vinous GREY "), Err(ThemeError::BuiltIn));

    // An edit of Vinous Grey is saved as a copy.
    let mut edited = ColourTheme::vinous_grey();
    edited.palette.accent = "#3e7ac0".to_string();
    assert_eq!(store.save(&edited).unwrap(), "Vinous Grey (copy)");
    assert_eq!(store.save(&edited).unwrap(), "Vinous Grey (copy 2)");
    assert!(!store.dir().join("Vinous Grey.ron").exists());
    assert_eq!(store.get(VINOUS_GREY).unwrap(), ColourTheme::vinous_grey());
    let copy = store.get("Vinous Grey (copy)").unwrap();
    assert_eq!(copy.palette.accent, "#3e7ac0");
    assert!(!copy.is_built_in());

    // A file planted under the name doesn't stand in for it.
    let mut planted = ColourTheme::vinous_grey();
    planted.palette.background = "#ffffff".to_string();
    fs::write(store.dir().join("Vinous Grey.ron"), planted.to_ron()).unwrap();
    fs::write(store.dir().join("vinous grey.ron"), planted.to_ron()).unwrap();
    assert_eq!(store.get(VINOUS_GREY).unwrap(), ColourTheme::vinous_grey());
    let (themes, errors) = store.list();
    assert_eq!(themes[0], ColourTheme::vinous_grey());
    assert_eq!(themes.iter().filter(|t| t.is_built_in()).count(), 1);
    assert_eq!(
        errors.iter().filter(|(_, e)| *e == ThemeError::BuiltIn).count(),
        2
    );
    let (theme, _) = app_theme(
        &ColourChoice::Theme(VINOUS_GREY.to_string()),
        AppTheme::Light,
        Some(&store),
    );
    assert_eq!(bg_hex(&theme), "#232629");
}

#[test]
fn follow_desktop_uses_system_theme() {
    let (_dir, store) = store();
    store.save(&desert()).unwrap();
    for desktop in [AppTheme::System, AppTheme::Dark, AppTheme::Light] {
        let (theme, err) = app_theme(&ColourChoice::FollowDesktop, desktop, Some(&store));
        assert_eq!(err, None);
        assert_eq!(theme, desktop.theme());
    }
}

#[test]
fn theme_round_trip_file() {
    let (_dir, store) = store();
    let t = desert();
    assert_eq!(store.save(&t).unwrap(), "Desert Night");
    // One readable file per theme, named after it.
    let path = store.dir().join("Desert Night.ron");
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains("#c08a3e"), "{text}");
    assert_eq!(ColourTheme::from_ron(&text).unwrap(), t);
    assert_eq!(store.get("Desert Night").unwrap(), t);
    let (themes, errors) = store.list();
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(
        themes.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(),
        [VINOUS_GREY, "Desert Night"]
    );
    // Chosen, it is what the app draws, whatever the desktop's choice.
    let (theme, err) = app_theme(
        &ColourChoice::Theme("Desert Night".to_string()),
        AppTheme::Light,
        Some(&store),
    );
    assert_eq!(err, None);
    assert_eq!(bg_hex(&theme), "#1e1b18");
    // Saving again replaces it; deleting removes it.
    let mut t2 = t.clone();
    t2.palette.text = "#ffffff".to_string();
    store.save(&t2).unwrap();
    assert_eq!(store.get("Desert Night").unwrap(), t2);
    store.delete("Desert Night").unwrap();
    assert!(!path.exists());
    assert_eq!(
        store.delete("Desert Night"),
        Err(ThemeError::NotFound("Desert Night".to_string()))
    );
}

#[test]
fn bad_theme_files_and_names_are_refused() {
    let (_dir, store) = store();
    fs::create_dir_all(store.dir()).unwrap();
    // Not RON; a bad colour; a file whose theme has another name.
    fs::write(store.dir().join("Broken.ron"), "(name: ").unwrap();
    let mut bad = desert();
    bad.name = "Bad Colour".to_string();
    let text = bad.to_ron().replace("#c08a3e", "wine");
    fs::write(store.dir().join("Bad Colour.ron"), text).unwrap();
    fs::write(store.dir().join("Other.ron"), desert().to_ron()).unwrap();
    let (themes, errors) = store.list();
    assert_eq!(themes, vec![ColourTheme::vinous_grey()]);
    assert_eq!(errors.len(), 3, "{errors:?}");
    assert!(
        errors
            .iter()
            .any(|(_, e)| matches!(e, ThemeError::BadColour { field, .. } if field == "accent"))
    );

    // Names that would leave the folder, hide the file or be blank.
    for name in ["", " x", "../x", "a/b", ".hidden", "a\nb", &"x".repeat(65)] {
        let mut t = desert();
        t.name = name.to_string();
        assert!(
            matches!(store.save(&t), Err(ThemeError::BadName(_))),
            "{name:?}"
        );
        assert!(matches!(store.get(name), Err(ThemeError::BadName(_))));
    }
    // A bad colour is never saved.
    let mut t = desert();
    t.palette.surface = "#12345".to_string();
    assert!(matches!(store.save(&t), Err(ThemeError::BadColour { .. })));
    let mut p = desert().palette;
    assert!(p.set("accent", "#ABCDEF").is_ok());
    assert_eq!(p.accent, "#abcdef");
    assert!(p.set("accent", "red").is_err());
    assert!(p.set("nope", "#000000").is_err());

    // A chosen theme that is gone falls back to Vinous Grey, with the reason.
    let (theme, err) = app_theme(
        &ColourChoice::Theme("Gone".to_string()),
        AppTheme::Dark,
        Some(&store),
    );
    assert_eq!(bg_hex(&theme), "#232629");
    assert_eq!(err, Some(ThemeError::NotFound("Gone".to_string())));
}
