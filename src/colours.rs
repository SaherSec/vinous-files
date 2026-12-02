// SPDX-License-Identifier: GPL-3.0-only

//! Vinous Files: colour themes.
//!
//! A colour theme is the eight colours COSMIC derives a whole theme from (the
//! inputs COSMIC Settings and Vinous OS's theme generator give COSMIC's
//! `ThemeBuilder`), so every colour the app draws follows from them. Themes are
//! saved by name as `<config>/cosmic/<app ID>/themes/<name>.ron` and shared as
//! those files.
//!
//! Vinous Grey is built in: it is never read from or written to disk, it can't
//! be deleted, and an edit of it saves as a copy ("Vinous Grey (copy)"), so
//! there is always a way back to it.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::{fmt, fs, io};

use cosmic::cosmic_theme::ThemeBuilder;
use cosmic::cosmic_theme::palette::{Srgb, Srgba};
use serde::{Deserialize, Serialize};

use crate::config::{AppTheme, ColourChoice, Config};

/// The built-in theme's name.
pub const VINOUS_GREY: &str = "Vinous Grey";
/// Longest theme name, in characters.
pub const MAX_NAME_CHARS: usize = 64;
/// Theme files are a few hundred bytes; anything far larger isn't one.
const MAX_FILE_BYTES: u64 = 64 * 1024;

/// The colours a theme is made from, each `#rrggbb`. Text, so a theme file
/// stays readable and hand-editable.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Palette {
    /// The window's background.
    pub background: String,
    /// Containers on it: the file list, the sidebar.
    pub surface: String,
    /// Raised elements and hover.
    pub raised: String,
    /// Text; COSMIC tints its neutral greys with it too.
    pub text: String,
    /// Selection, focus, buttons.
    pub accent: String,
    pub success: String,
    pub warning: String,
    pub destructive: String,
}

/// The palette's fields, in the order the settings page shows them.
pub const PALETTE_FIELDS: [&str; 8] = [
    "background",
    "surface",
    "raised",
    "text",
    "accent",
    "success",
    "warning",
    "destructive",
];

impl Palette {
    /// The colour named by one of `PALETTE_FIELDS`.
    pub fn get(&self, field: &str) -> Option<&str> {
        Some(match field {
            "background" => &self.background,
            "surface" => &self.surface,
            "raised" => &self.raised,
            "text" => &self.text,
            "accent" => &self.accent,
            "success" => &self.success,
            "warning" => &self.warning,
            "destructive" => &self.destructive,
            _ => return None,
        })
    }

    /// Sets the colour named by one of `PALETTE_FIELDS`, if `value` is one.
    pub fn set(&mut self, field: &str, value: &str) -> Result<(), ThemeError> {
        let bad = || ThemeError::BadColour {
            field: field.to_string(),
            value: value.to_string(),
        };
        if parse_hex(value).is_none() {
            return Err(bad());
        }
        let slot = match field {
            "background" => &mut self.background,
            "surface" => &mut self.surface,
            "raised" => &mut self.raised,
            "text" => &mut self.text,
            "accent" => &mut self.accent,
            "success" => &mut self.success,
            "warning" => &mut self.warning,
            "destructive" => &mut self.destructive,
            _ => return Err(bad()),
        };
        *slot = value.to_ascii_lowercase();
        Ok(())
    }

    /// Every colour must be `#rrggbb`.
    pub fn validate(&self) -> Result<(), ThemeError> {
        for field in PALETTE_FIELDS {
            let value = self.get(field).unwrap_or_default();
            if parse_hex(value).is_none() {
                return Err(ThemeError::BadColour {
                    field: field.to_string(),
                    value: value.to_string(),
                });
            }
        }
        Ok(())
    }
}

/// A named colour theme.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ColourTheme {
    pub name: String,
    /// Built on COSMIC's dark defaults (true) or its light ones. Vinous Grey
    /// is dark; a user's own theme may be either.
    #[serde(default = "default_dark")]
    pub dark: bool,
    pub palette: Palette,
}

fn default_dark() -> bool {
    true
}

impl ColourTheme {
    /// Vinous Grey, the values of Vinous OS's `assets/palette.tsv`.
    pub fn vinous_grey() -> Self {
        Self {
            name: VINOUS_GREY.to_string(),
            dark: true,
            palette: Palette {
                background: "#232629".to_string(),
                surface: "#2b2f33".to_string(),
                raised: "#33383d".to_string(),
                text: "#c8ccd0".to_string(),
                accent: "#a02f46".to_string(),
                success: "#7fa88a".to_string(),
                warning: "#c4a96b".to_string(),
                destructive: "#c27a7a".to_string(),
            },
        }
    }

    pub fn is_built_in(&self) -> bool {
        is_reserved(&self.name)
    }

    /// Reads a theme file's text; the name and every colour are checked.
    pub fn from_ron(text: &str) -> Result<Self, ThemeError> {
        let theme: Self =
            ron::de::from_str(text).map_err(|err| ThemeError::Parse(err.to_string()))?;
        check_name(&theme.name)?;
        theme.palette.validate()?;
        Ok(theme)
    }

    pub fn to_ron(&self) -> String {
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .expect("a colour theme always serializes")
    }
}

/// Is this Vinous Grey's name (any case, surrounding spaces ignored)?
pub fn is_reserved(name: &str) -> bool {
    name.trim().eq_ignore_ascii_case(VINOUS_GREY)
}

/// A theme name is also its file name: no path separators, no leading dot, no
/// control characters, no surrounding spaces, 1 to `MAX_NAME_CHARS` characters.
pub fn check_name(name: &str) -> Result<(), ThemeError> {
    let ok = !name.is_empty()
        && name.trim() == name
        && name.chars().count() <= MAX_NAME_CHARS
        && !name.starts_with('.')
        && !name.chars().any(|c| c == '/' || c == '\\' || c.is_control());
    if ok {
        Ok(())
    } else {
        Err(ThemeError::BadName(name.to_string()))
    }
}

/// `#rrggbb` (either case) to a colour; anything else is `None`.
pub fn parse_hex(s: &str) -> Option<Srgb> {
    let hex = s.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(hex, 16).ok()?;
    let c = |shift: u32| ((v >> shift) & 0xff) as f32 / 255.0;
    Some(Srgb::new(c(16), c(8), c(0)))
}

fn rgba(c: Srgb) -> Srgba {
    Srgba::new(c.red, c.green, c.blue, 1.0)
}

/// The libcosmic theme for a colour theme: the same `ThemeBuilder` calls as
/// Vinous OS's theme generator, so Vinous Grey here is the desktop's.
pub fn to_cosmic_theme(theme: &ColourTheme) -> cosmic::Theme {
    let colour = |field: &str| {
        theme
            .palette
            .get(field)
            .and_then(parse_hex)
            .unwrap_or_else(|| Srgb::new(0.5, 0.5, 0.5))
    };
    let base = if theme.dark {
        ThemeBuilder::dark()
    } else {
        ThemeBuilder::light()
    };
    let mut builder = base
        .bg_color(rgba(colour("background")))
        .primary_container_bg(rgba(colour("surface")))
        .text_tint(colour("text"))
        .accent(colour("accent"))
        .success(colour("success"))
        .warning(colour("warning"))
        .destructive(colour("destructive"));
    builder.secondary_container_bg = Some(rgba(colour("raised")));
    let mut built = builder.build();
    built.name.clone_from(&theme.name);
    cosmic::Theme::custom(Arc::new(built))
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ThemeError {
    /// Vinous Grey can't be deleted, and no file can stand in for it.
    BuiltIn,
    BadName(String),
    BadColour { field: String, value: String },
    NotFound(String),
    Parse(String),
    Io(String),
}

impl fmt::Display for ThemeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BuiltIn => write!(f, "{VINOUS_GREY} is built in: it can't be deleted or replaced"),
            Self::BadName(name) => write!(f, "not a usable theme name: {name:?}"),
            Self::BadColour { field, value } => {
                write!(f, "{field}: {value:?} is not a #rrggbb colour")
            }
            Self::NotFound(name) => write!(f, "no colour theme named {name:?}"),
            Self::Parse(err) => write!(f, "not a colour theme: {err}"),
            Self::Io(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for ThemeError {}

fn io_error(path: &Path, err: io::Error) -> ThemeError {
    ThemeError::Io(format!("{}: {err}", path.display()))
}

/// The user's saved colour themes: one `<name>.ron` file each.
#[derive(Clone, Debug)]
pub struct ThemeStore {
    dir: PathBuf,
}

impl ThemeStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// `~/.config/cosmic/io.github.sahersec.VinousFiles/themes`.
    pub fn user() -> Option<Self> {
        use cosmic::Application;
        let config = dirs::config_dir()?;
        Some(Self::new(
            config
                .join("cosmic")
                .join(crate::app::App::APP_ID)
                .join("themes"),
        ))
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}.ron"))
    }

    /// Reads one theme file: a regular file (not a link), small, whose theme
    /// is named like the file.
    fn read(&self, path: &Path, expected: &str) -> Result<ColourTheme, ThemeError> {
        let meta = fs::symlink_metadata(path).map_err(|err| match err.kind() {
            io::ErrorKind::NotFound => ThemeError::NotFound(expected.to_string()),
            _ => io_error(path, err),
        })?;
        if !meta.is_file() {
            return Err(ThemeError::Parse(format!(
                "{} is not a regular file",
                path.display()
            )));
        }
        if meta.len() > MAX_FILE_BYTES {
            return Err(ThemeError::Parse(format!("{} is too large", path.display())));
        }
        let text = fs::read_to_string(path).map_err(|err| io_error(path, err))?;
        let theme = ColourTheme::from_ron(&text)?;
        if theme.name != expected {
            return Err(ThemeError::Parse(format!(
                "{} holds a theme named {:?}",
                path.display(),
                theme.name
            )));
        }
        Ok(theme)
    }

    /// Vinous Grey first, then the saved themes by name; what couldn't be read
    /// is returned beside them (a file named Vinous Grey included).
    pub fn list(&self) -> (Vec<ColourTheme>, Vec<(PathBuf, ThemeError)>) {
        let mut themes = Vec::new();
        let mut errors = Vec::new();
        if let Ok(entries) = fs::read_dir(&self.dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("ron") {
                    continue;
                }
                let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                    errors.push((path.clone(), ThemeError::BadName(path.display().to_string())));
                    continue;
                };
                if is_reserved(stem) {
                    errors.push((path.clone(), ThemeError::BuiltIn));
                    continue;
                }
                match check_name(stem).and_then(|()| self.read(&path, stem)) {
                    Ok(theme) => themes.push(theme),
                    Err(err) => errors.push((path.clone(), err)),
                }
            }
        }
        themes.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        themes.insert(0, ColourTheme::vinous_grey());
        (themes, errors)
    }

    /// The theme with this name; Vinous Grey always resolves to the built-in.
    pub fn get(&self, name: &str) -> Result<ColourTheme, ThemeError> {
        if is_reserved(name) {
            return Ok(ColourTheme::vinous_grey());
        }
        check_name(name)?;
        self.read(&self.path(name), name)
    }

    /// Saves a theme under its name, replacing a saved theme of that name.
    /// Vinous Grey itself is never replaced: an edit of it is saved as the
    /// first free "Vinous Grey (copy)", "Vinous Grey (copy 2)", …
    /// Returns the name it was saved under.
    pub fn save(&self, theme: &ColourTheme) -> Result<String, ThemeError> {
        theme.palette.validate()?;
        let name = if theme.is_built_in() {
            self.free_copy_name()
        } else {
            check_name(&theme.name)?;
            theme.name.clone()
        };
        let mut saved = theme.clone();
        saved.name.clone_from(&name);
        fs::create_dir_all(&self.dir).map_err(|err| io_error(&self.dir, err))?;
        let path = self.path(&name);
        let tmp = self.dir.join(format!(".{name}.ron.tmp"));
        fs::write(&tmp, saved.to_ron()).map_err(|err| io_error(&tmp, err))?;
        fs::rename(&tmp, &path).map_err(|err| {
            let _ = fs::remove_file(&tmp);
            io_error(&path, err)
        })?;
        Ok(name)
    }

    fn free_copy_name(&self) -> String {
        (1..)
            .map(|n| match n {
                1 => format!("{VINOUS_GREY} (copy)"),
                n => format!("{VINOUS_GREY} (copy {n})"),
            })
            .find(|name| fs::symlink_metadata(self.path(name)).is_err())
            .expect("an unbounded range always has a free name")
    }

    /// Deletes a saved theme. Vinous Grey can't be deleted.
    pub fn delete(&self, name: &str) -> Result<(), ThemeError> {
        if is_reserved(name) {
            return Err(ThemeError::BuiltIn);
        }
        check_name(name)?;
        let path = self.path(name);
        fs::remove_file(&path).map_err(|err| match err.kind() {
            io::ErrorKind::NotFound => ThemeError::NotFound(name.to_string()),
            _ => io_error(&path, err),
        })
    }
}

/// The app's theme for a colour choice. Following the desktop uses upstream's
/// own choice (match desktop, dark, light); a named theme that can't be read
/// falls back to Vinous Grey, and the reason is returned for the log.
pub fn app_theme(
    choice: &ColourChoice,
    desktop: AppTheme,
    store: Option<&ThemeStore>,
) -> (cosmic::Theme, Option<ThemeError>) {
    match choice {
        ColourChoice::FollowDesktop => (desktop.theme(), None),
        ColourChoice::Theme(name) => {
            let found = match store {
                Some(store) => store.get(name),
                None if is_reserved(name) => Ok(ColourTheme::vinous_grey()),
                None => Err(ThemeError::NotFound(name.clone())),
            };
            match found {
                Ok(theme) => (to_cosmic_theme(&theme), None),
                Err(err) => (to_cosmic_theme(&ColourTheme::vinous_grey()), Some(err)),
            }
        }
    }
}

/// The theme for the app's config, from the user's theme store; a fallback is
/// logged.
pub fn theme_for_config(config: &Config) -> cosmic::Theme {
    let store = ThemeStore::user();
    let (theme, err) = app_theme(&config.colours, config.app_theme, store.as_ref());
    if let Some(err) = err {
        log::warn!("colour theme: {err}; using {VINOUS_GREY}");
    }
    theme
}

#[cfg(test)]
#[path = "colours_tests.rs"]
mod tests;
