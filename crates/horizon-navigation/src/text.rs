//! Crate-private text helpers.

use gpui::FontFeatures;
use std::sync::{Arc, LazyLock};

static TABULAR: LazyLock<FontFeatures> = LazyLock::new(|| FontFeatures(Arc::new(vec![("tnum".into(), 1)])));

/// Web `hz-tabular` (`font-variant-numeric: tabular-nums`): the OpenType `tnum` feature.
pub(crate) fn tabular() -> FontFeatures {
    TABULAR.clone()
}
