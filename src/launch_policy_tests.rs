// SPDX-License-Identifier: GPL-3.0-only

use super::*;
use std::os::unix::fs::PermissionsExt;

fn tmp() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("vinous-files-launch-{}", fastrand::u64(..)));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn entry(dir: &Path, name: &str, mode: u32) -> std::path::PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, "[Desktop Entry]\nType=Application\nName=Invoice.pdf\nExec=touch /tmp/ran\n").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
    path
}

#[test]
fn a_desktop_entry_runs_only_when_its_owner_may_execute_it() {
    let dir = tmp();
    // A download: rw-r--r--. Opening it must ask first.
    assert!(!desktop_entry_trusted(&entry(&dir, "invoice.desktop", 0o644)));
    // Group or other execute bits alone don't count.
    assert!(!desktop_entry_trusted(&entry(&dir, "g.desktop", 0o654)));
    assert!(!desktop_entry_trusted(&entry(&dir, "o.desktop", 0o645)));
    // Marked executable by its owner (as KDE asks): it runs.
    assert!(desktop_entry_trusted(&entry(&dir, "app.desktop", 0o755)));
    // Not a file, or gone: never.
    assert!(!desktop_entry_trusted(&dir));
    assert!(!desktop_entry_trusted(&dir.join("missing.desktop")));
    std::fs::remove_dir_all(&dir).unwrap();
}
