// SPDX-License-Identifier: GPL-3.0-only

//! Vinous Files: the settings page (view, columns, sidebar, header bar,
//! shortcuts, colour theme, behaviour) and the settings and theme files.
//! What a change does is decided in `crate::settings_page` (pure, tested);
//! this module is the page and its messages.

use super::*;

use crate::colours::{ColourTheme, PALETTE_FIELDS, ThemeStore, VINOUS_GREY, parse_hex};
use crate::config::{ColourChoice, Column};
use crate::key_bind::{ACTIONS, conflicts, format_key_bind, keys_for};
use crate::settings_page::{self, Edit, MAX_IMPORT_BYTES, Move, Section};

/// What a file dialog opened from the settings page is for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Purpose {
    ExportSettings,
    ImportSettings,
    ExportTheme,
    ImportTheme,
}

#[derive(Clone, Debug)]
pub enum VinousMsg {
    Edit(Edit),
    ShortcutText(String, String),
    ShortcutSubmit(String),
    ShowShortcuts(bool),
    /// Opens (from the current theme) or closes the colour editor.
    ThemeEdit(bool),
    DraftName(String),
    DraftColour(&'static str, String),
    DraftDark(bool),
    ThemeSave,
    ThemeDelete,
    Dialog(Purpose),
    DialogResult(Purpose, DialogResult),
}

/// The page's own state (what is being typed; the theme list).
#[derive(Debug, Default)]
pub struct VinousUi {
    /// "Follow the desktop", then every theme (Vinous Grey first).
    theme_names: Vec<String>,
    shortcut_text: BTreeMap<String, String>,
    shortcut_error: Option<String>,
    show_shortcuts: bool,
    draft: Option<ColourTheme>,
    draft_text: BTreeMap<&'static str, String>,
    draft_error: Option<String>,
}

/// Theme files are a few hundred bytes.
const MAX_THEME_BYTES: u64 = 64 * 1024;

fn column_label(column: Column) -> String {
    match column {
        Column::Name => fl!("name"),
        Column::Size => fl!("size"),
        Column::Modified => fl!("modified"),
        Column::Type => fl!("column-type"),
        Column::Permissions => fl!("column-permissions"),
        Column::Owner => fl!("owner"),
        Column::Unknown => String::from("?"),
    }
}

fn section_label(section: SidebarSection) -> String {
    match section {
        SidebarSection::Recents => fl!("recents"),
        SidebarSection::Favorites => fl!("sidebar-favorites"),
        SidebarSection::Trash => fl!("trash"),
        SidebarSection::Network => fl!("networks"),
        SidebarSection::Drives => fl!("sidebar-drives"),
        SidebarSection::Unknown => String::from("?"),
    }
}

fn toolbar_label(item: ToolbarItem) -> String {
    match item {
        ToolbarItem::Menu => fl!("toolbar-menu"),
        ToolbarItem::Search => fl!("toolbar-search"),
        ToolbarItem::Back => fl!("toolbar-back"),
        ToolbarItem::Forward => fl!("toolbar-forward"),
        ToolbarItem::Up => fl!("toolbar-up"),
        ToolbarItem::NewFolder => fl!("toolbar-new-folder"),
        ToolbarItem::ViewToggle => fl!("toolbar-view"),
        ToolbarItem::ShowHidden => fl!("toolbar-hidden"),
        ToolbarItem::Reload => fl!("toolbar-reload"),
        ToolbarItem::Spacer => fl!("toolbar-spacer"),
        ToolbarItem::Unknown => String::from("?"),
    }
}

fn colour_label(field: &str) -> String {
    match field {
        "background" => fl!("colour-background"),
        "surface" => fl!("colour-surface"),
        "raised" => fl!("colour-raised"),
        "text" => fl!("colour-text"),
        "accent" => fl!("colour-accent"),
        "success" => fl!("colour-success"),
        "warning" => fl!("colour-warning"),
        "destructive" => fl!("colour-destructive"),
        other => other.to_string(),
    }
}

/// "WindowNew" → "Window new".
fn action_label(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    for (i, c) in name.chars().enumerate() {
        if i > 0 && c.is_uppercase() {
            out.push(' ');
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

fn action_name(action: Action) -> &'static str {
    ACTIONS
        .iter()
        .find(|(_, a)| *a == action)
        .map_or("?", |(n, _)| n)
}

fn edit(e: Edit) -> Message {
    Message::Vinous(VinousMsg::Edit(e))
}

/// The up/down buttons of a reorderable row.
fn move_buttons<'a>(
    shown: bool,
    on_move: impl Fn(Move) -> Edit,
) -> [Element<'a, Message>; 2] {
    let button = |icon_name: &'static str, to: Move| -> Element<'a, Message> {
        widget::button::icon(icon::from_name(icon_name))
            .on_press_maybe(shown.then(|| edit(on_move(to))))
            .into()
    };
    [
        button("go-up-symbolic", Move::Earlier),
        button("go-down-symbolic", Move::Later),
    ]
}

fn reset_item<'a>(section: Section) -> Element<'a, Message> {
    settings::item_row(vec![
        space::horizontal().into(),
        widget::button::text(fl!("reset"))
            .on_press(edit(Edit::Reset(section)))
            .into(),
    ])
    .into()
}

fn read_limited(path: &Path, max: u64) -> Result<String, String> {
    let meta = fs::metadata(path).map_err(|err| err.to_string())?;
    if !meta.is_file() || meta.len() > max {
        return Err(format!("{} is not a settings file", path.display()));
    }
    fs::read_to_string(path).map_err(|err| err.to_string())
}

impl App {
    fn vinous_toast(&mut self, text: String) -> Task<Message> {
        self.toasts
            .push(widget::toaster::Toast::new(text))
            .map(cosmic::Action::App)
    }

    /// Re-reads the saved colour themes for the page's list.
    pub(super) fn vinous_refresh_themes(&mut self) {
        let (themes, errors) = ThemeStore::user().map_or_else(
            || (vec![ColourTheme::vinous_grey()], Vec::new()),
            |store| store.list(),
        );
        for (path, err) in errors {
            log::warn!("colour theme {}: {err}", path.display());
        }
        self.vinous_ui.theme_names = std::iter::once(fl!("follow-desktop"))
            .chain(themes.into_iter().map(|t| t.name))
            .collect();
    }

    /// The chosen colour theme (Vinous Grey when following the desktop or
    /// when the chosen one can't be read).
    fn vinous_current_theme(&self) -> ColourTheme {
        match &self.config.colours {
            ColourChoice::Theme(name) => ThemeStore::user()
                .and_then(|store| store.get(name).ok())
                .unwrap_or_else(ColourTheme::vinous_grey),
            ColourChoice::FollowDesktop => ColourTheme::vinous_grey(),
        }
    }

    /// Stores every field of `new` that differs from the current config,
    /// as `config_set!` does, then applies it.
    fn vinous_save_config(&mut self, new: Config) -> Task<Message> {
        if new.sidebar.shown != self.config.sidebar.shown {
            self.core.nav_bar_set_toggled(new.sidebar.shown);
        }
        macro_rules! save {
            ($($field:ident),* $(,)?) => {$(
                if new.$field != self.config.$field {
                    match &self.config_handler {
                        Some(handler) => {
                            if let Err(err) = paste::paste! {
                                self.config.[<set_ $field>](handler, new.$field.clone())
                            } {
                                log::warn!("failed to save config {:?}: {}", stringify!($field), err);
                            }
                        }
                        None => self.config.$field = new.$field.clone(),
                    }
                }
            )*};
        }
        save!(
            app_theme,
            dialog,
            desktop,
            context_actions,
            thumb_cfg,
            favorites,
            show_details,
            show_recents,
            tab,
            type_to_search,
            columns,
            sidebar,
            toolbar,
            shortcuts,
            colours,
        );
        self.update_config()
    }

    pub(super) fn update_vinous(&mut self, msg: VinousMsg) -> Task<Message> {
        match msg {
            VinousMsg::Edit(e) => {
                let mut new = self.config.clone();
                for warning in settings_page::apply(&mut new, e) {
                    log::warn!("config: {warning:?} (the default is used)");
                }
                return self.vinous_save_config(new);
            }
            VinousMsg::ShortcutText(action, text) => {
                self.vinous_ui.shortcut_text.insert(action, text);
            }
            VinousMsg::ShortcutSubmit(action) => {
                let Some(text) = self.vinous_ui.shortcut_text.get(&action).cloned() else {
                    return Task::none();
                };
                match settings_page::parse_shortcut_field(&text) {
                    Ok(keys) => {
                        self.vinous_ui.shortcut_text.remove(&action);
                        self.vinous_ui.shortcut_error = None;
                        return self.update_vinous(VinousMsg::Edit(Edit::Shortcut(action, keys)));
                    }
                    Err(key) => {
                        self.vinous_ui.shortcut_error = Some(fl!(
                            "shortcut-bad-key",
                            action = action_label(&action),
                            key = key
                        ));
                    }
                }
            }
            VinousMsg::ShowShortcuts(on) => self.vinous_ui.show_shortcuts = on,
            VinousMsg::ThemeEdit(true) => {
                let base = self.vinous_current_theme();
                self.vinous_ui.draft_text = PALETTE_FIELDS
                    .iter()
                    .map(|f| (*f, base.palette.get(f).unwrap_or_default().to_string()))
                    .collect();
                self.vinous_ui.draft = Some(base);
                self.vinous_ui.draft_error = None;
            }
            VinousMsg::ThemeEdit(false) => {
                self.vinous_ui.draft = None;
                self.vinous_ui.draft_error = None;
            }
            VinousMsg::DraftName(name) => {
                if let Some(draft) = &mut self.vinous_ui.draft {
                    draft.name = name;
                }
            }
            VinousMsg::DraftColour(field, text) => {
                if let Some(draft) = &mut self.vinous_ui.draft {
                    // A partly typed colour stays in the field only.
                    let _ = draft.palette.set(field, text.trim());
                }
                self.vinous_ui.draft_text.insert(field, text);
            }
            VinousMsg::DraftDark(dark) => {
                if let Some(draft) = &mut self.vinous_ui.draft {
                    draft.dark = dark;
                }
            }
            VinousMsg::ThemeSave => {
                let Some(mut draft) = self.vinous_ui.draft.clone() else {
                    return Task::none();
                };
                for field in PALETTE_FIELDS {
                    let text = self.vinous_ui.draft_text.get(field).map_or("", |t| t.trim());
                    if parse_hex(text).is_none() {
                        self.vinous_ui.draft_error =
                            Some(fl!("bad-colour", field = colour_label(field), value = text));
                        return Task::none();
                    }
                }
                draft.name = draft.name.trim().to_string();
                let saved = ThemeStore::user()
                    .ok_or_else(|| "no configuration folder".to_string())
                    .and_then(|store| store.save(&draft).map_err(|err| err.to_string()));
                match saved {
                    Ok(name) => {
                        self.vinous_ui.draft = None;
                        self.vinous_ui.draft_error = None;
                        self.vinous_refresh_themes();
                        let toast = self.vinous_toast(fl!("theme-saved", name = name.clone()));
                        let chosen = self.update_vinous(VinousMsg::Edit(Edit::Colours(
                            ColourChoice::Theme(name),
                        )));
                        return Task::batch([toast, chosen]);
                    }
                    Err(err) => self.vinous_ui.draft_error = Some(err),
                }
            }
            VinousMsg::ThemeDelete => {
                let ColourChoice::Theme(name) = self.config.colours.clone() else {
                    return Task::none();
                };
                let deleted = ThemeStore::user()
                    .ok_or_else(|| "no configuration folder".to_string())
                    .and_then(|store| store.delete(&name).map_err(|err| err.to_string()));
                return match deleted {
                    Ok(()) => {
                        self.vinous_refresh_themes();
                        let toast = self.vinous_toast(fl!("theme-deleted", name = name));
                        let back = self.update_vinous(VinousMsg::Edit(Edit::Colours(
                            ColourChoice::default(),
                        )));
                        Task::batch([toast, back])
                    }
                    Err(err) => self.vinous_toast(err),
                };
            }
            VinousMsg::Dialog(purpose) => return self.vinous_dialog(purpose),
            VinousMsg::DialogResult(purpose, result) => {
                if let Some(dialog) = self.file_dialog_opt.take() {
                    self.windows.remove(&dialog.window_id());
                }
                let DialogResult::Open(paths) = result else {
                    return Task::none();
                };
                let Some(path) = paths.into_iter().next() else {
                    return Task::none();
                };
                return self.vinous_file(purpose, &path);
            }
        }
        Task::none()
    }

    fn vinous_dialog(&mut self, purpose: Purpose) -> Task<Message> {
        let mut tasks = Vec::new();
        if let Some(old) = self.file_dialog_opt.take() {
            let old_id = old.window_id();
            self.windows.remove(&old_id);
            tasks.push(window::close(old_id));
        }
        let (kind, title) = match purpose {
            Purpose::ExportSettings => (
                DialogKind::SaveFile {
                    filename: "vinous-files-settings.ron".to_string(),
                },
                fl!("export-settings"),
            ),
            Purpose::ExportTheme => (
                DialogKind::SaveFile {
                    filename: format!("{}.ron", self.vinous_current_theme().name),
                },
                fl!("export-theme"),
            ),
            Purpose::ImportSettings => (DialogKind::OpenFile, fl!("import-settings")),
            Purpose::ImportTheme => (DialogKind::OpenFile, fl!("import-theme")),
        };
        let mut dialog_settings = DialogSettings::new().kind(kind);
        if let Some(home) = dirs::home_dir() {
            dialog_settings = dialog_settings.path(home);
        }
        let (mut dialog, dialog_task) = Dialog::new(
            dialog_settings,
            Message::FileDialogMessage,
            move |result| Message::Vinous(VinousMsg::DialogResult(purpose, result)),
        );
        let title_task = dialog.set_title(title);
        self.windows
            .insert(dialog.window_id(), Window::new(WindowKind::FileDialog(None)));
        self.file_dialog_opt = Some(dialog);
        tasks.push(title_task);
        tasks.push(dialog_task);
        Task::batch(tasks)
    }

    /// Writes or reads the chosen file. An import is checked completely
    /// before anything changes.
    fn vinous_file(&mut self, purpose: Purpose, path: &Path) -> Task<Message> {
        let shown = path.display().to_string();
        let outcome: Result<(String, Task<Message>), String> = match purpose {
            Purpose::ExportSettings => {
                let themes = ThemeStore::user().map(|s| s.list().0).unwrap_or_default();
                fs::write(path, settings_page::export(&self.config, &themes))
                    .map(|()| (fl!("settings-exported", path = shown.clone()), Task::none()))
                    .map_err(|err| fl!("export-failed", error = err.to_string()))
            }
            Purpose::ExportTheme => fs::write(path, self.vinous_current_theme().to_ron())
                .map(|()| (fl!("theme-exported", path = shown.clone()), Task::none()))
                .map_err(|err| fl!("export-failed", error = err.to_string())),
            Purpose::ImportSettings => {
                let read = read_limited(path, MAX_IMPORT_BYTES as u64).and_then(|text| {
                    settings_page::import(&text).map_err(|err| err.to_string())
                });
                match read {
                    Err(err) => Err(fl!("import-failed", error = err)),
                    Ok(imported) => {
                        for warning in &imported.warnings {
                            log::warn!("config: {warning:?} in {shown} (the default is used)");
                        }
                        let store = ThemeStore::user();
                        let saved = imported.themes.iter().try_for_each(|theme| {
                            store
                                .as_ref()
                                .ok_or_else(|| "no configuration folder".to_string())
                                .and_then(|s| s.save(theme).map(drop).map_err(|e| e.to_string()))
                        });
                        match saved {
                            Err(err) => Err(fl!("import-failed", error = err)),
                            Ok(()) => {
                                self.vinous_refresh_themes();
                                let mut config = imported.config;
                                // Kept per instance, as on a live edit.
                                config.tab.military_time = self.config.tab.military_time;
                                let task = self.vinous_save_config(config);
                                Ok((fl!("settings-imported", path = shown.clone()), task))
                            }
                        }
                    }
                }
            }
            Purpose::ImportTheme => {
                let read = read_limited(path, MAX_THEME_BYTES)
                    .and_then(|text| ColourTheme::from_ron(&text).map_err(|e| e.to_string()))
                    .and_then(|theme| {
                        if theme.is_built_in() {
                            Err(crate::colours::ThemeError::BuiltIn.to_string())
                        } else {
                            ThemeStore::user()
                                .ok_or_else(|| "no configuration folder".to_string())
                                .and_then(|s| s.save(&theme).map_err(|e| e.to_string()))
                        }
                    });
                match read {
                    Err(err) => Err(fl!("import-failed", error = err)),
                    Ok(name) => {
                        self.vinous_refresh_themes();
                        let task = self.update_vinous(VinousMsg::Edit(Edit::Colours(
                            ColourChoice::Theme(name.clone()),
                        )));
                        Ok((fl!("theme-imported", name = name), task))
                    }
                }
            }
        };
        match outcome {
            Ok((text, task)) => {
                log::info!("{text}");
                Task::batch([self.vinous_toast(text), task])
            }
            Err(text) => {
                log::warn!("{text}");
                self.vinous_toast(text)
            }
        }
    }

    /// The settings page's sections.
    pub(super) fn vinous_settings(&self) -> Vec<Element<'_, Message>> {
        let cfg = &self.config;
        let ui = &self.vinous_ui;
        let mut sections: Vec<Element<'_, Message>> = Vec::new();

        // Colour theme.
        let selected = match &cfg.colours {
            ColourChoice::FollowDesktop => Some(0),
            ColourChoice::Theme(name) => ui.theme_names.iter().skip(1).position(|n| n == name).map(|i| i + 1),
        };
        let mut colours = settings::section().title(fl!("colour-theme")).add(
            settings::item::builder(fl!("colour-theme")).control(widget::dropdown(
                ui.theme_names.clone(),
                selected,
                {
                    let names = ui.theme_names.clone();
                    move |i| {
                        edit(Edit::Colours(match i {
                            0 => ColourChoice::FollowDesktop,
                            i => ColourChoice::Theme(names.get(i).cloned().unwrap_or_else(|| VINOUS_GREY.to_string())),
                        }))
                    }
                },
            )),
        );
        if cfg.colours == ColourChoice::FollowDesktop {
            let app_theme_selected = match cfg.app_theme {
                AppTheme::Dark => 1,
                AppTheme::Light => 2,
                AppTheme::System => 0,
            };
            colours = colours.add(settings::item::builder(fl!("theme")).control(widget::dropdown(
                &self.app_themes,
                Some(app_theme_selected),
                |index| {
                    edit(Edit::DesktopTheme(match index {
                        1 => AppTheme::Dark,
                        2 => AppTheme::Light,
                        _ => AppTheme::System,
                    }))
                },
            )));
        }
        let deletable = matches!(&cfg.colours, ColourChoice::Theme(n) if !crate::colours::is_reserved(n));
        colours = colours.add(
            widget::flex_row(vec![
                widget::button::standard(fl!("edit-colours"))
                    .on_press(Message::Vinous(VinousMsg::ThemeEdit(ui.draft.is_none())))
                    .into(),
                widget::button::standard(fl!("delete"))
                    .on_press_maybe(deletable.then_some(Message::Vinous(VinousMsg::ThemeDelete)))
                    .into(),
                widget::button::standard(fl!("import-theme"))
                    .on_press(Message::Vinous(VinousMsg::Dialog(Purpose::ImportTheme)))
                    .into(),
                widget::button::standard(fl!("export-theme"))
                    .on_press(Message::Vinous(VinousMsg::Dialog(Purpose::ExportTheme)))
                    .into(),
            ])
            .row_spacing(theme::spacing().space_xxs)
            .column_spacing(theme::spacing().space_xxs),
        );
        if let Some(draft) = &ui.draft {
            colours = colours.add(settings::item::builder(fl!("theme-name")).control(
                widget::text_input("", draft.name.clone())
                    .on_input(|s| Message::Vinous(VinousMsg::DraftName(s)))
                    .width(Length::Fixed(200.0)),
            ));
            if draft.is_built_in() {
                colours = colours.add(widget::text::caption(fl!("theme-copy-note")));
            }
            colours = colours.add(
                settings::item::builder(fl!("theme-dark"))
                    .toggler(draft.dark, |b| Message::Vinous(VinousMsg::DraftDark(b))),
            );
            for field in PALETTE_FIELDS {
                let text = ui.draft_text.get(field).cloned().unwrap_or_default();
                let swatch = parse_hex(text.trim()).map_or(Color::TRANSPARENT, |c| {
                    Color::from_rgb(c.red, c.green, c.blue)
                });
                colours = colours.add(settings::item_row(vec![
                    widget::text::body(colour_label(field)).width(Length::Fill).into(),
                    widget::container(space::horizontal().width(Length::Fixed(24.0)))
                        .height(Length::Fixed(24.0))
                        .style(move |theme: &cosmic::Theme| widget::container::Style {
                            background: Some(swatch.into()),
                            border: cosmic::iced::Border {
                                color: theme.cosmic().palette.neutral_6.into(),
                                width: 1.0,
                                radius: 4.0.into(),
                            },
                            ..Default::default()
                        })
                        .into(),
                    widget::text_input("#rrggbb", text)
                        .on_input(move |s| Message::Vinous(VinousMsg::DraftColour(field, s)))
                        .width(Length::Fixed(110.0))
                        .into(),
                ]));
            }
            if let Some(err) = &ui.draft_error {
                colours = colours.add(widget::text::body(err.clone()));
            }
            colours = colours.add(settings::item_row(vec![
                space::horizontal().into(),
                widget::button::standard(fl!("cancel"))
                    .on_press(Message::Vinous(VinousMsg::ThemeEdit(false)))
                    .into(),
                widget::button::suggested(fl!("save"))
                    .on_press(Message::Vinous(VinousMsg::ThemeSave))
                    .into(),
            ]));
        }
        sections.push(colours.add(reset_item(Section::Colours)).into());

        // View.
        let view_selected = match cfg.tab.view {
            tab::View::List => 0,
            tab::View::Grid => 1,
        };
        sections.push(
            settings::section()
                .title(fl!("view"))
                .add(settings::item::builder(fl!("view")).control(widget::dropdown(
                    vec![fl!("list-view"), fl!("grid-view")],
                    Some(view_selected),
                    |i| edit(Edit::View(if i == 1 { tab::View::Grid } else { tab::View::List })),
                )))
                .add(settings::item::builder(fl!("icon-size-list")).control(
                    widget::spin_button(
                        format!("{} %", cfg.tab.icon_sizes.list.get()),
                        cfg.tab.icon_sizes.list.get(),
                        settings_page::ICON_SIZE_STEP,
                        settings_page::ICON_SIZE_MIN,
                        settings_page::ICON_SIZE_MAX,
                        |p| edit(Edit::IconSize(tab::View::List, p)),
                    ),
                ))
                .add(settings::item::builder(fl!("icon-size-grid")).control(
                    widget::spin_button(
                        format!("{} %", cfg.tab.icon_sizes.grid.get()),
                        cfg.tab.icon_sizes.grid.get(),
                        settings_page::ICON_SIZE_STEP,
                        settings_page::ICON_SIZE_MIN,
                        settings_page::ICON_SIZE_MAX,
                        |p| edit(Edit::IconSize(tab::View::Grid, p)),
                    ),
                ))
                .add(
                    settings::item::builder(fl!("list-directories-first"))
                        .toggler(cfg.tab.folders_first, |b| edit(Edit::FoldersFirst(b))),
                )
                .add(
                    settings::item::builder(fl!("show-hidden-files"))
                        .toggler(cfg.tab.show_hidden, |b| edit(Edit::ShowHidden(b))),
                )
                .add(reset_item(Section::View))
                .into(),
        );

        // Columns.
        let mut columns = settings::section().title(fl!("columns"));
        for (column, shown) in settings_page::column_rows(cfg) {
            let width = cfg.columns.width(column);
            let mut row: Vec<Element<'_, Message>> = vec![
                widget::text::body(column_label(column)).width(Length::Fill).into(),
            ];
            if shown {
                row.push(
                    widget::spin_button(
                        width.to_string(),
                        width,
                        10,
                        Column::MIN_WIDTH,
                        Column::MAX_WIDTH,
                        move |w| edit(Edit::ColumnWidth(column, w)),
                    )
                    .into(),
                );
            }
            row.extend(move_buttons(shown && column != Column::Name, move |to| {
                Edit::ColumnMove(column, to)
            }));
            row.push(
                widget::toggler(shown)
                    .on_toggle_maybe(
                        (column != Column::Name)
                            .then_some(move |b| edit(Edit::ColumnShown(column, b))),
                    )
                    .into(),
            );
            columns = columns.add(settings::item_row(row));
        }
        sections.push(columns.add(reset_item(Section::Columns)).into());

        // Sidebar.
        let mut sidebar = settings::section()
            .title(fl!("sidebar"))
            .add(
                settings::item::builder(fl!("sidebar-shown"))
                    .toggler(cfg.sidebar.shown, |b| edit(Edit::SidebarShown(b))),
            )
            .add(settings::item::builder(fl!("sidebar-side")).control(widget::dropdown(
                vec![fl!("side-left"), fl!("side-right")],
                Some(usize::from(cfg.sidebar.side == Side::Right)),
                |i| edit(Edit::SidebarSide(if i == 1 { Side::Right } else { Side::Left })),
            )));
        for (section, shown) in settings_page::sidebar_rows(cfg) {
            let mut row: Vec<Element<'_, Message>> =
                vec![widget::text::body(section_label(section)).width(Length::Fill).into()];
            row.extend(move_buttons(shown, move |to| Edit::SidebarSectionMove(section, to)));
            row.push(
                widget::toggler(shown)
                    .on_toggle(move |b| edit(Edit::SidebarSectionShown(section, b)))
                    .into(),
            );
            sidebar = sidebar.add(settings::item_row(row));
        }
        sections.push(sidebar.add(reset_item(Section::Sidebar)).into());

        // Header bar.
        let mut toolbar = settings::section().title(fl!("toolbar"));
        for (item, shown) in settings_page::toolbar_rows(cfg) {
            let mut row: Vec<Element<'_, Message>> =
                vec![widget::text::body(toolbar_label(item)).width(Length::Fill).into()];
            row.extend(move_buttons(shown, move |to| Edit::ToolbarItemMove(item, to)));
            row.push(
                widget::toggler(shown)
                    .on_toggle(move |b| edit(Edit::ToolbarItemShown(item, b)))
                    .into(),
            );
            toolbar = toolbar.add(settings::item_row(row));
        }
        sections.push(toolbar.add(reset_item(Section::Toolbar)).into());

        // Shortcuts: conflicts first, then (on request) every action.
        let mode = self.mode.tab_mode();
        let mut shortcuts = settings::section().title(fl!("shortcuts"));
        for (key, actions) in conflicts(&mode, &cfg.shortcuts) {
            let first = action_label(action_name(actions[0]));
            let others = actions[1..]
                .iter()
                .map(|a| action_label(action_name(*a)))
                .collect::<Vec<_>>()
                .join(", ");
            shortcuts = shortcuts.add(widget::text::body(fl!(
                "shortcut-conflict",
                key = format_key_bind(&key),
                first = first,
                others = others
            )));
        }
        if let Some(err) = &ui.shortcut_error {
            shortcuts = shortcuts.add(widget::text::body(err.clone()));
        }
        shortcuts = shortcuts.add(
            settings::item::builder(fl!("shortcuts-show"))
                .toggler(ui.show_shortcuts, |b| Message::Vinous(VinousMsg::ShowShortcuts(b))),
        );
        if ui.show_shortcuts {
            shortcuts = shortcuts.add(widget::text::caption(fl!("shortcuts-hint")));
            for (name, action) in ACTIONS {
                let name: &'static str = name;
                let text = ui.shortcut_text.get(name).cloned().unwrap_or_else(|| {
                    keys_for(&mode, &cfg.shortcuts, *action)
                        .iter()
                        .map(format_key_bind)
                        .collect::<Vec<_>>()
                        .join(", ")
                });
                let rebound = cfg.shortcuts.0.contains_key(name);
                shortcuts = shortcuts.add(settings::item_row(vec![
                    widget::text::body(action_label(name)).width(Length::Fill).into(),
                    widget::text_input("", text)
                        .on_input(move |s| Message::Vinous(VinousMsg::ShortcutText(name.to_string(), s)))
                        .on_submit(move |_| Message::Vinous(VinousMsg::ShortcutSubmit(name.to_string())))
                        .width(Length::Fixed(160.0))
                        .into(),
                    widget::button::text(fl!("shortcut-default"))
                        .on_press_maybe(rebound.then(|| edit(Edit::ShortcutDefault(name.to_string()))))
                        .into(),
                ]));
            }
        }
        sections.push(shortcuts.add(reset_item(Section::Shortcuts)).into());

        // Behaviour: upstream's options.
        sections.push(
            settings::section()
                .title(fl!("behaviour"))
                .add(
                    settings::item::builder(fl!("single-click"))
                        .toggler(cfg.tab.single_click, |b| edit(Edit::SingleClick(b))),
                )
                .add(
                    settings::item::builder(fl!("show-recents"))
                        .toggler(cfg.show_recents, |b| edit(Edit::ShowRecents(b))),
                )
                .add(widget::text::heading(fl!("type-to-search")))
                .add(settings::item::builder(fl!("type-to-search-recursive")).radio(
                    TypeToSearch::Recursive,
                    Some(cfg.type_to_search),
                    Message::SetTypeToSearch,
                ))
                .add(settings::item::builder(fl!("type-to-search-enter-path")).radio(
                    TypeToSearch::EnterPath,
                    Some(cfg.type_to_search),
                    Message::SetTypeToSearch,
                ))
                .add(settings::item::builder(fl!("type-to-search-select")).radio(
                    TypeToSearch::SelectByPrefix,
                    Some(cfg.type_to_search),
                    Message::SetTypeToSearch,
                ))
                .add(reset_item(Section::Behaviour))
                .into(),
        );

        // All settings: one file, or back to the defaults.
        sections.push(
            settings::section()
                .title(fl!("all-settings"))
                .add(
                    widget::flex_row(vec![
                        widget::button::standard(fl!("import-settings"))
                            .on_press(Message::Vinous(VinousMsg::Dialog(Purpose::ImportSettings)))
                            .into(),
                        widget::button::standard(fl!("export-settings"))
                            .on_press(Message::Vinous(VinousMsg::Dialog(Purpose::ExportSettings)))
                            .into(),
                        widget::button::destructive(fl!("reset-all"))
                            .on_press(edit(Edit::ResetAll))
                            .into(),
                    ])
                    .row_spacing(theme::spacing().space_xxs)
                    .column_spacing(theme::spacing().space_xxs),
                )
                .into(),
        );
        sections
    }
}
