use std::collections::HashMap;
use std::path::Path;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::{AppError, ErrorCode, Result};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PdfImportRow {
    pub article: String,
    pub description: String,
    pub quantity: f64,
    pub source_price: f64,
}

#[derive(Debug, Clone)]
pub struct PartLookup {
    pub part_id: i64,
    pub original_name: String,
    pub russian_name: Option<String>,
    pub unit_weight_kg: Option<f64>,
    pub tnved_code: Option<String>,
    pub oktru_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EnrichedPdfRow {
    pub article: String,
    pub description: String,
    pub quantity: f64,
    pub source_price: f64,
    pub unit_price_usd: f64,
    pub matched: bool,
    pub part_id: Option<i64>,
    pub russian_name: String,
    // The legacy API uses an empty string when the part or optional value is absent.
    pub unit_weight_kg: serde_json::Value,
    pub tnved_code: String,
    pub oktru_code: String,
    pub total_price_usd: f64,
    pub total_weight_kg: f64,
}

pub fn parse_great_plains_text(text: &str) -> Result<Vec<PdfImportRow>> {
    let pattern = Regex::new(
        r"^\s*([A-Z0-9][A-Z0-9-]*)\s+(.+?)\s+0\s+(\d+(?:\.\d+)?)\s+\d+\s+EA\s+[\d,.]+\s+US\s+[\d,.]+\s+US\s+([\d,.]+)\s+US\s+[\d,.]+\s+US\s*$",
    ).expect("constant Great Plains pattern is valid");
    let mut rows = Vec::new();
    for line in text.lines() {
        if let Some(captures) = pattern.captures(line) {
            let article = captures
                .get(1)
                .map(|m| m.as_str().trim())
                .unwrap_or_default();
            let description = captures
                .get(2)
                .map(|m| m.as_str().trim())
                .unwrap_or_default();
            let quantity = captures
                .get(3)
                .and_then(|m| m.as_str().parse::<f64>().ok())
                .ok_or_else(|| {
                    AppError::new(
                        ErrorCode::ImportParse,
                        "Не удалось прочитать количество в PDF",
                    )
                })?;
            let source_price = captures
                .get(4)
                .and_then(|m| m.as_str().replace(',', "").trim().parse::<f64>().ok())
                .ok_or_else(|| {
                    AppError::new(ErrorCode::ImportParse, "Не удалось прочитать цену в PDF")
                })?;
            rows.push(PdfImportRow {
                article: article.to_owned(),
                description: description.to_owned(),
                quantity,
                source_price: crate::formatting::python_round(source_price, 2),
            });
        }
    }
    if rows.is_empty() {
        return Err(AppError::new(
            ErrorCode::ImportParse,
            "В PDF не найдены строки таблицы Great Plains",
        ));
    }
    Ok(rows)
}

/// Extracts page text using the approved Pdfium binding. The caller supplies
/// the bundled Pdfium library path; no system-wide install is required.
pub fn extract_pdf_text(pdf_path: &Path, pdfium_library: &Path) -> Result<String> {
    use pdfium_render::prelude::{Pdfium, PdfiumError};

    let bindings = Pdfium::bind_to_library(pdfium_library).map_err(|_: PdfiumError| {
        AppError::new(
            ErrorCode::ImportParse,
            "Не удалось загрузить компонент чтения PDF",
        )
    })?;
    let pdfium = Pdfium::new(bindings);
    let document = pdfium
        .load_pdf_from_file(pdf_path, None)
        .map_err(|_| AppError::new(ErrorCode::ImportParse, "Не удалось открыть PDF"))?;
    let mut text = String::new();
    for page in document.pages().iter() {
        let content = page
            .text()
            .map_err(|_| AppError::new(ErrorCode::ImportParse, "Не удалось извлечь текст PDF"))?
            .all();
        text.push_str(&content);
        text.push('\n');
    }
    Ok(text)
}

pub fn parse_pdf(pdf_path: &Path, pdfium_library: &Path) -> Result<Vec<PdfImportRow>> {
    let text = extract_pdf_text(pdf_path, pdfium_library)?;
    parse_great_plains_text(&text)
}

pub fn enrich_rows(
    rows: &[PdfImportRow],
    parts: &HashMap<String, PartLookup>,
) -> Vec<EnrichedPdfRow> {
    rows.iter()
        .map(|row| {
            let key = row.article.trim().to_uppercase();
            let part = parts.get(&key);
            let price = crate::formatting::python_round(row.source_price * 1.2, 2);
            let weight = part.and_then(|p| p.unit_weight_kg);
            EnrichedPdfRow {
                article: row.article.clone(),
                description: part
                    .map(|p| p.original_name.clone())
                    .unwrap_or_else(|| row.description.clone()),
                quantity: row.quantity,
                source_price: row.source_price,
                unit_price_usd: price,
                matched: part.is_some(),
                part_id: part.map(|p| p.part_id),
                russian_name: part
                    .and_then(|p| p.russian_name.clone())
                    .unwrap_or_default(),
                unit_weight_kg: weight
                    .map(serde_json::Value::from)
                    .unwrap_or_else(|| serde_json::Value::String(String::new())),
                tnved_code: part.and_then(|p| p.tnved_code.clone()).unwrap_or_default(),
                oktru_code: part.and_then(|p| p.oktru_code.clone()).unwrap_or_default(),
                total_price_usd: crate::formatting::python_round(price * row.quantity, 2),
                total_weight_kg: crate::formatting::python_round(
                    weight.unwrap_or(0.0) * row.quantity,
                    3,
                ),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "BOLT-1 Steel Bolt 0 2 1 EA 0 US 0 US 10.55 US 0 US\n\
WASHER-2 Large washer 0 1.5 1 EA 0 US 0 US 2,345.67 US 0 US";

    #[test]
    fn extracts_pdf_rows_and_rounds_source_price_like_python() {
        let rows = parse_great_plains_text(SAMPLE).unwrap();
        assert_eq!(
            rows[0],
            PdfImportRow {
                article: "BOLT-1".into(),
                description: "Steel Bolt".into(),
                quantity: 2.0,
                source_price: 10.55,
            }
        );
        assert_eq!(rows[1].source_price, 2345.67);
    }

    #[test]
    fn enriches_matching_and_unmatched_rows_with_legacy_empty_values() {
        let rows = parse_great_plains_text(SAMPLE).unwrap();
        let parts = HashMap::from([(
            "BOLT-1".into(),
            PartLookup {
                part_id: 4,
                original_name: "Bolt".into(),
                russian_name: Some("Болт".into()),
                unit_weight_kg: Some(0.25),
                tnved_code: Some("T1".into()),
                oktru_code: None,
            },
        )]);
        let result = enrich_rows(&rows, &parts);
        assert!(result[0].matched);
        assert_eq!(result[0].total_weight_kg, 0.5);
        assert_eq!(
            result[1].unit_weight_kg,
            serde_json::Value::String(String::new())
        );
        assert_eq!(result[1].total_weight_kg, 0.0);
    }

    #[test]
    fn rejects_text_without_matching_great_plains_rows() {
        assert_eq!(
            parse_great_plains_text("No matching rows")
                .unwrap_err()
                .code,
            ErrorCode::ImportParse
        );
    }
}
