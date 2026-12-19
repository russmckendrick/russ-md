//! Everything in Russ.MD that is not UI.
//!
//! The notes folder, notes, the index, markdown, diagrams, export and settings will live
//! here so they can be tested without a window and shared by the app and the MCP server.
//! This crate never depends on GPUI or Tokio.
//!
//! Milestone 0 only establishes the crate. The modules arrive with the milestones that
//! need them (see `docs/development/plan.md`, section 5.3).

/// The app's name as shown to the user.
pub const APP_NAME: &str = "Russ.MD";

/// The macOS bundle identifier (decision 9 in the plan).
pub const BUNDLE_IDENTIFIER: &str = "md.russ.RussMD";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundle_identifier_is_reverse_dns_of_the_domain() {
        assert_eq!(APP_NAME.to_lowercase(), "russ.md");
        assert!(BUNDLE_IDENTIFIER.starts_with("md.russ."));
    }
}
