// SPDX-License-Identifier: GPL-3.0-only

//! Vinous Files: when an opened file may run without asking first.

use std::path::Path;

/// Opening a desktop entry (a `.desktop` file) runs its `Exec=` command, and
/// the desktop shows such a file by its own `Name=` and `Icon=` (a
/// downloaded `invoice.desktop` can look like "Invoice.pdf"). So it runs
/// straight away only when its owner may execute it, as in KDE; otherwise
/// the app asks first ("Set executable and launch?", with the file's name).
pub fn desktop_entry_trusted(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o100 != 0)
}

#[cfg(test)]
#[path = "launch_policy_tests.rs"]
mod tests;
