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

pub use build::{
    HEADER_FIELDS, build as build_report, build_sheet, header_preview, kind_title,
    new_header_layout,
};
pub use defs::{
    GroupBy, HeaderOptions, Look, PageBreak, QuantityMode, ReportDef, ReportError, ReportFont,
    ReportKind, ReportSettings,
};
pub use doc::Document;
pub use ksched_layout::fonts;
pub use page::{LineMode, Page, PageStyle, Paper, paginate};
