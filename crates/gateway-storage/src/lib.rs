//! Gateway operational persistence boundary. No database exists in Phase 1.

/// Marker for future gateway-owned operational storage.
#[derive(Debug, Default)]
pub struct StorageBoundary;
