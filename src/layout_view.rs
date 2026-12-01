// SPDX-License-Identifier: GPL-3.0-only
//! Vinous Files: what the views draw, decided from the config. The view
//! functions in `app.rs` and `tab.rs` follow these, and the tests here
//! check them without a window.

use crate::config::{Column, Columns, Side, Sidebar, SidebarSection, Toolbar, ToolbarItem};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ColumnWidth {
    /// Takes the width the other columns leave.
    Fill,
    Fixed(f32),
}

/// The list view's columns, in order, with their widths.
pub fn list_columns(columns: &Columns) -> Vec<(Column, ColumnWidth)> {
    columns
        .shown
        .iter()
        .filter(|c| **c != Column::Unknown)
        .map(|&c| {
            let width = if c == Column::Name {
                ColumnWidth::Fill
            } else {
                ColumnWidth::Fixed(f32::from(columns.width(c)))
            };
            (c, width)
        })
        .collect()
}

/// Below this width the list view is condensed (one caption line per item),
/// as COSMIC Files does below the width of its three columns.
pub fn list_min_width(columns: &Columns) -> f32 {
    list_columns(columns)
        .iter()
        .map(|(c, w)| match w {
            ColumnWidth::Fill => f32::from(c.default_width()),
            ColumnWidth::Fixed(w) => *w,
        })
        .sum()
}

/// Where the sidebar is drawn: `None` when it is hidden. `active` is the
/// header's sidebar button (it starts as `sidebar.shown`).
pub fn nav_placement(sidebar: &Sidebar, active: bool) -> Option<Side> {
    active.then_some(sidebar.side)
}

/// Sections in the same group have no divider between them.
pub fn section_group(section: SidebarSection) -> u8 {
    match section {
        SidebarSection::Recents | SidebarSection::Favorites => 0,
        SidebarSection::Trash => 1,
        SidebarSection::Network => 2,
        SidebarSection::Drives => 3,
        SidebarSection::Unknown => 4,
    }
}

/// The header's items: those before the first `Spacer` at its start, the
/// rest at its end.
pub fn header_items(toolbar: &Toolbar) -> (Vec<ToolbarItem>, Vec<ToolbarItem>) {
    let (mut start, mut end) = (Vec::new(), Vec::new());
    let mut at_end = false;
    for &item in &toolbar.items {
        match item {
            ToolbarItem::Spacer => at_end = true,
            ToolbarItem::Unknown => {}
            _ if at_end => end.push(item),
            _ => start.push(item),
        }
    }
    (start, end)
}

/// "drwxr-xr-x", as `ls -l` shows it (setuid/setgid/sticky included).
pub fn format_mode(mode: u32, is_dir: bool) -> String {
    let bit = |mask: u32, c: char| if mode & mask != 0 { c } else { '-' };
    // The x position also shows setuid/setgid/sticky: s/t when x is set too,
    // S/T when it isn't.
    let exec = |x: u32, special: u32, set: char| match (mode & x != 0, mode & special != 0) {
        (true, true) => set,
        (false, true) => set.to_ascii_uppercase(),
        (true, false) => 'x',
        (false, false) => '-',
    };
    [
        if is_dir { 'd' } else { '-' },
        bit(0o400, 'r'),
        bit(0o200, 'w'),
        exec(0o100, 0o4000, 's'),
        bit(0o040, 'r'),
        bit(0o020, 'w'),
        exec(0o010, 0o2000, 's'),
        bit(0o004, 'r'),
        bit(0o002, 'w'),
        exec(0o001, 0o1000, 't'),
    ]
    .iter()
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    #[test]
    fn list_view_shows_configured_columns_in_order() {
        let mut c = Config::default();
        assert_eq!(
            list_columns(&c.columns),
            vec![
                (Column::Name, ColumnWidth::Fill),
                (Column::Modified, ColumnWidth::Fixed(200.0)),
                (Column::Size, ColumnWidth::Fixed(100.0)),
            ]
        );
        assert_eq!(list_min_width(&c.columns), 600.0);
        c.columns.shown = vec![Column::Type, Column::Name, Column::Owner, Column::Size];
        c.columns.widths.insert(Column::Owner, 80);
        assert_eq!(
            list_columns(&c.columns),
            vec![
                (Column::Type, ColumnWidth::Fixed(160.0)),
                (Column::Name, ColumnWidth::Fill),
                (Column::Owner, ColumnWidth::Fixed(80.0)),
                (Column::Size, ColumnWidth::Fixed(100.0)),
            ]
        );
        assert_eq!(list_min_width(&c.columns), 160.0 + 300.0 + 80.0 + 100.0);
    }

    #[test]
    fn hidden_sidebar_not_in_layout() {
        let mut s = Sidebar::default();
        assert_eq!(nav_placement(&s, true), Some(Side::Left));
        assert_eq!(nav_placement(&s, false), None);
        s.side = Side::Right;
        assert_eq!(nav_placement(&s, true), Some(Side::Right));
        s.shown = false;
        // `shown` is where the header's button starts; once off, nothing.
        assert_eq!(nav_placement(&s, s.shown), None);
    }

    #[test]
    fn sidebar_groups_keep_upstream_dividers() {
        use SidebarSection::*;
        // Upstream: no divider between Recents and the favourites, one
        // above Trash, Networks and the drives.
        assert_eq!(section_group(Recents), section_group(Favorites));
        let groups: Vec<u8> = [Trash, Network, Drives].map(section_group).to_vec();
        assert!(!groups.contains(&section_group(Recents)));
        assert!(groups[0] != groups[1] && groups[1] != groups[2] && groups[0] != groups[2]);
    }

    #[test]
    fn permissions_column_text() {
        assert_eq!(format_mode(0o755, true), "drwxr-xr-x");
        assert_eq!(format_mode(0o644, false), "-rw-r--r--");
        assert_eq!(format_mode(0o4755, false), "-rwsr-xr-x");
        assert_eq!(format_mode(0o2750, true), "drwxr-s---");
        assert_eq!(format_mode(0o1777, true), "drwxrwxrwt");
        assert_eq!(format_mode(0o1640, false), "-rw-r----T");
    }

    #[test]
    fn toolbar_items_in_configured_order() {
        use ToolbarItem::*;
        assert_eq!(header_items(&Toolbar::default()), (vec![Menu], vec![Search]));
        let t = Toolbar {
            items: vec![Back, Forward, Menu, Spacer, Reload, Search, Unknown],
        };
        assert_eq!(header_items(&t), (vec![Back, Forward, Menu], vec![Reload, Search]));
        let t = Toolbar {
            items: vec![Search, Menu],
        };
        assert_eq!(header_items(&t), (vec![Search, Menu], vec![]));
    }
}
