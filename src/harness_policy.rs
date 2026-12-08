// owner: HarnessPolicy (CLI harness override policy); allowed imports: std; forbidden imports: external crates; callers/tests: cli.rs, harness.rs, main.rs; verification: cargo test.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HarnessPolicy {
    Auto,
    Force,
    Disable,
}
