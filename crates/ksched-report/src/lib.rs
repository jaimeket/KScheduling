//! Reports (plan M5): definitions, builders, page layout, PDF and Excel export.

pub mod build;
pub mod csv;
pub mod defs;
pub mod doc;
#[cfg(test)]
mod fixture;
pub mod page;
pub mod pdf;
pub mod xlsx;

pub use build::{build as build_report, kind_title};
pub use defs::{
    GroupBy, HeaderOptions, PageBreak, QuantityMode, ReportDef, ReportError, ReportFont,
    ReportKind, ReportSettings,
};
pub use doc::Document;
pub use ksched_layout::fonts;
pub use page::{LineMode, Page, PageStyle, Paper, paginate};
