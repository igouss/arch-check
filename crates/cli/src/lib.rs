mod extract;
mod scan;

use std::path::Path;

use arch_check_core::ir::RepoSnapshot;

#[must_use]
pub fn scan_repo(root: &Path) -> RepoSnapshot {
    scan::scan_repo(root)
}
