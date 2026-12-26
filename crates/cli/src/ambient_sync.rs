use std::fs;
use std::path::Path;

use arch_check_core::ir::Language;
use arch_check_core::{merge_clippy_ambient, render_rust_ambient};

use crate::scan::{load_ambient, scan_repo};

pub fn sync_rust_ambient(root: &Path) -> Result<usize, String> {
    let authorities = load_ambient(root);
    let snapshot = scan_repo(root);
    let mut updated = 0usize;

    for unit in &snapshot.units {
        if unit.language != Language::Rust || unit.is_tier0_file_unit {
            continue;
        }
        let Some(role) = unit.role else {
            continue;
        };
        if !role.is_ambient_scoped() {
            continue;
        }
        let Some(clippy_rel) = &unit.clippy_toml_path else {
            continue;
        };
        let clippy_path = root.join(clippy_rel);
        let existing = fs::read_to_string(&clippy_path).unwrap_or_default();
        let generated = render_rust_ambient(&unit.name, &authorities);
        let next = merge_clippy_ambient(&existing, &generated);
        fs::write(&clippy_path, next)
            .map_err(|err| {
                format!("error[arch::ungranted_ambient_authority] {clippy_rel}: Failed to write clippy.toml ({err}).")
            })?;
        updated += 1;
    }

    Ok(updated)
}
