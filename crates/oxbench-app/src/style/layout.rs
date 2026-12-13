//! The widths at which layouts fold, so every screen narrows the same way as the window
//! shrinks.

/// Below this window width the sidebar shows only icons.
pub const COMPACT_SIDEBAR_BELOW: f32 = 1000.0;
/// The icon-only sidebar's width.
pub const COMPACT_SIDEBAR_WIDTH: f32 = 64.0;
/// Below this content width a side list (item types, settings sections) becomes a dropdown
/// or tabs above the page, so the page keeps a usable width.
pub const SIDE_LIST_FROM: f32 = 860.0;
/// Below this width, fields that share a row stack one per line.
pub const STACK_FIELDS_BELOW: f32 = 520.0;
/// Below this width, a page's two columns (a form and its advice) stack.
pub const STACK_COLUMNS_BELOW: f32 = 680.0;
/// The vault shows its types pane beside the list and details only from this content width.
pub const VAULT_TYPES_PANE_FROM: f32 = 1000.0;
/// Below this content width the vault shows the list or one item's details, not both.
pub const VAULT_SINGLE_PANE_BELOW: f32 = 700.0;
