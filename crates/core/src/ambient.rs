use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::ir::AmbientAuthority;

const AMBIENT_MARKER_PREFIX: &str = "# BEGIN GENERATED AMBIENT";
pub const AMBIENT_BEGIN_MARKER: &str =
    "# BEGIN GENERATED AMBIENT (arch::ungranted_ambient_authority)";
pub const AMBIENT_END_MARKER: &str =
    "# END GENERATED AMBIENT (arch::ungranted_ambient_authority)";

#[must_use]
pub fn render_rust_ambient(crate_name: &str, authorities: &[AmbientAuthority]) -> String {
    let mut methods = Vec::new();
    let mut types = Vec::new();
    for auth in authorities {
        if auth.granted.iter().any(|g| g == crate_name) {
            continue;
        }
        methods.extend(auth.paths.iter().cloned());
        types.extend(auth.types.iter().cloned());
    }
    let mut out = String::from(AMBIENT_BEGIN_MARKER);
    out.push('\n');
    out.push_str("disallowed-methods = [\n");
    for method in methods {
        out.push_str(&format!("    \"{method}\",\n"));
    }
    out.push_str("]\ndisallowed-types = [\n");
    for ty in types {
        out.push_str(&format!("    \"{ty}\",\n"));
    }
    out.push_str("]\n");
    out.push_str(AMBIENT_END_MARKER);
    out.push('\n');
    out
}

#[must_use]
pub fn merge_clippy_ambient(existing: &str, generated: &str) -> String {
    let prefix = match existing.find(AMBIENT_MARKER_PREFIX) {
        Some(idx) => existing.get(..idx).unwrap_or("").trim_end(),
        None => existing.trim_end(),
    };
    if prefix.is_empty() {
        String::from(generated)
    } else {
        format!("{prefix}\n\n{generated}")
    }
}
