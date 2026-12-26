#![no_std]

// Comments mentioning unsafe operations, async tasks, or print labels remain allowed.
pub struct PolicySummary {
    pub label: &'static str,
}

pub fn describe_policy() -> PolicySummary {
    PolicySummary {
        label: "Keep domain logic safe, synchronous, and free of stdio or host I/O.",
    }
}
