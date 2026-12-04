pub mod document_models;
pub mod documents_docx;
pub mod documents_xlsx;
pub mod error;
pub mod files;
pub mod formatting;
pub mod pdf_import;
pub mod services;
pub mod translation;
pub mod validation;
pub mod xlsx_import;

pub use error::{AppError, ErrorCode, Result};

#[cfg(test)]
mod golden_tests;
