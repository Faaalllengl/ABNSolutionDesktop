use std::path::Path;

use calamine::{Data, Reader, open_workbook_auto};
use serde::{Deserialize, Serialize};

use crate::{AppError, ErrorCode, Result};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BaseUpdateRow {
    pub article: String,
    pub original_name: Option<String>,
    pub russian_name: Option<String>,
    pub unit_weight_kg: Option<f64>,
    pub tnved_code: Option<String>,
    pub oktru_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct IdentificationImportRow {
    pub article: String,
    pub russian_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TnvedImportRow {
    pub article: String,
    pub tnved_code: String,
}

fn cell_text(cell: Option<&Data>) -> String {
    match cell {
        None | Some(Data::Empty) => String::new(),
        Some(Data::Bool(true)) => "True".into(),
        Some(Data::Bool(false)) => "False".into(),
        Some(value) => value.to_string(),
    }
    .trim()
    .to_owned()
}

fn header_key(value: &str) -> String {
    value
        .to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || ('а'..='я').contains(c))
        .collect()
}

fn field_for_header(key: &str) -> Option<&'static str> {
    const ALIASES: [(&str, &[&str]); 6] = [
        ("article", &["артикул", "article", "partnumber", "номер"]),
        (
            "original_name",
            &[
                "английское название",
                "наименование",
                "описание",
                "originalname",
                "description",
            ],
        ),
        (
            "russian_name",
            &["русское название", "русскоеназвание", "russianname"],
        ),
        (
            "unit_weight_kg",
            &["вескг", "вес", "unitweightkg", "весзаединицу"],
        ),
        (
            "tnved_code",
            &["тнвэд", "тнвэдкод", "кодтнвэд", "tnved", "tnvedcode"],
        ),
        (
            "oktru_code",
            &["октру", "октрукод", "кодоктру", "oktru", "oktrucode"],
        ),
    ];
    ALIASES.iter().find_map(|(field, aliases)| {
        aliases
            .iter()
            .any(|name| header_key(name) == key)
            .then_some(*field)
    })
}

pub fn parse_base_update_rows(rows: &[Vec<String>]) -> Result<Vec<BaseUpdateRow>> {
    let header = rows.first().map(Vec::as_slice).unwrap_or_default();
    let mut indexes = std::collections::HashMap::<&str, usize>::new();
    for (index, cell) in header.iter().enumerate() {
        if let Some(field) = field_for_header(&header_key(cell)) {
            indexes.insert(field, index);
        }
    }
    const LEGACY_ORDER: [&str; 6] = [
        "article",
        "original_name",
        "russian_name",
        "tnved_code",
        "oktru_code",
        "unit_weight_kg",
    ];
    if header.len() >= 6 {
        for (index, field) in LEGACY_ORDER.iter().enumerate() {
            indexes.entry(field).or_insert(index);
        }
    }
    let article_index = *indexes.get("article").ok_or_else(|| {
        AppError::new(ErrorCode::ImportParse, "В XLSX не найден столбец «Артикул»")
    })?;

    let mut result = Vec::new();
    for row in rows.iter().skip(1) {
        let get = |field: &str| {
            indexes
                .get(field)
                .map(|index| row.get(*index).cloned().unwrap_or_default())
        };
        let article = row
            .get(article_index)
            .cloned()
            .unwrap_or_default()
            .trim()
            .to_owned();
        if article.is_empty() {
            continue;
        }
        let weight = match get("unit_weight_kg") {
            Some(value) if !value.is_empty() => {
                Some(value.replace(',', ".").parse::<f64>().map_err(|_| {
                    AppError::new(
                        ErrorCode::ImportParse,
                        format!("Некорректный вес для артикула {article}"),
                    )
                })?)
            }
            _ => None,
        };
        result.push(BaseUpdateRow {
            article,
            original_name: get("original_name"),
            russian_name: get("russian_name"),
            unit_weight_kg: weight,
            tnved_code: get("tnved_code"),
            oktru_code: get("oktru_code"),
        });
    }
    Ok(result)
}

pub fn import_base_update_xlsx(path: &Path) -> Result<Vec<BaseUpdateRow>> {
    let mut workbook = open_workbook_auto(path)
        .map_err(|_| AppError::new(ErrorCode::ImportParse, "Не удалось прочитать XLSX"))?;
    let sheet = workbook
        .worksheet_range_at(0)
        .ok_or_else(|| AppError::new(ErrorCode::ImportParse, "В XLSX отсутствует лист"))?
        .map_err(|_| AppError::new(ErrorCode::ImportParse, "Не удалось прочитать лист XLSX"))?;
    let rows = sheet
        .rows()
        .map(|row| row.iter().map(|cell| cell_text(Some(cell))).collect())
        .collect::<Vec<Vec<String>>>();
    parse_base_update_rows(&rows)
}

pub fn parse_tnved_import_rows(rows: &[Vec<String>]) -> Result<Vec<TnvedImportRow>> {
    let mut result = Vec::new();
    let mut seen = std::collections::HashMap::<String, String>::new();
    for (index, row) in rows.iter().enumerate() {
        let article = row.first().cloned().unwrap_or_default().trim().to_owned();
        let tnved_code = row.get(1).cloned().unwrap_or_default().trim().to_owned();
        if article.is_empty() && tnved_code.is_empty() {
            continue;
        }
        let article_header = header_key(&article);
        if index == 0
            && (article_header.starts_with("артикул")
                || article_header.starts_with("article")
                || article_header.starts_with("partnumber"))
        {
            continue;
        }
        if article.is_empty() {
            return Err(AppError::new(
                ErrorCode::ImportParse,
                format!("В строке {} указан код ТН ВЭД без артикула", index + 1),
            ));
        }
        if tnved_code.is_empty() {
            return Err(AppError::new(
                ErrorCode::ImportParse,
                format!("Для артикула {article} не указан код ТН ВЭД (строка {})", index + 1),
            ));
        }
        let key = article.to_uppercase();
        if let Some(previous) = seen.get(&key) {
            if previous != &tnved_code {
                return Err(AppError::new(
                    ErrorCode::ImportParse,
                    format!("Для артикула {article} в файле указаны разные коды ТН ВЭД"),
                ));
            }
            continue;
        }
        seen.insert(key, tnved_code.clone());
        result.push(TnvedImportRow { article, tnved_code });
    }
    if result.is_empty() {
        return Err(AppError::new(
            ErrorCode::ImportParse,
            "В XLSX не найдены строки с артикулами и кодами ТН ВЭД",
        ));
    }
    Ok(result)
}

pub fn import_tnved_xlsx(path: &Path) -> Result<Vec<TnvedImportRow>> {
    let mut workbook = open_workbook_auto(path)
        .map_err(|_| AppError::new(ErrorCode::ImportParse, "Не удалось прочитать XLSX"))?;
    let sheet = workbook
        .worksheet_range_at(0)
        .ok_or_else(|| AppError::new(ErrorCode::ImportParse, "В XLSX отсутствует лист"))?
        .map_err(|_| AppError::new(ErrorCode::ImportParse, "Не удалось прочитать лист XLSX"))?;
    let rows = sheet
        .rows()
        .map(|row| row.iter().map(|cell| cell_text(Some(cell))).collect())
        .collect::<Vec<Vec<String>>>();
    parse_tnved_import_rows(&rows)
}

pub fn parse_identification_import_rows(rows: &[Vec<String>]) -> Vec<IdentificationImportRow> {
    let mut result = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (index, row) in rows.iter().enumerate() {
        let article = row.first().cloned().unwrap_or_default().trim().to_owned();
        let russian_name = row.get(1).cloned().unwrap_or_default().trim().to_owned();
        if article.is_empty() && russian_name.is_empty() {
            continue;
        }
        if index == 0
            && (article.to_lowercase().starts_with("артикул")
                || ["article", "part number", "номер запчасти"]
                    .contains(&article.to_lowercase().as_str()))
        {
            continue;
        }
        if article.is_empty() || !seen.insert(article.to_uppercase()) {
            continue;
        }
        result.push(IdentificationImportRow {
            article,
            russian_name,
        });
    }
    result
}

pub fn import_identification_xlsx(path: &Path) -> Result<Vec<IdentificationImportRow>> {
    let mut workbook = open_workbook_auto(path)
        .map_err(|_| AppError::new(ErrorCode::ImportParse, "Не удалось прочитать XLSX"))?;
    let sheet = workbook
        .worksheet_range_at(0)
        .ok_or_else(|| AppError::new(ErrorCode::ImportParse, "В XLSX отсутствует лист"))?
        .map_err(|_| AppError::new(ErrorCode::ImportParse, "Не удалось прочитать лист XLSX"))?;
    let rows = sheet
        .rows()
        .map(|row| row.iter().map(|cell| cell_text(Some(cell))).collect())
        .collect::<Vec<Vec<String>>>();
    Ok(parse_identification_import_rows(&rows))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_header_aliases_and_legacy_order() {
        let rows = vec![
            vec![
                "Артикул".into(),
                "Description".into(),
                "Русское название".into(),
                "Вес, кг".into(),
                "ТНВЭД".into(),
                "ОКТРУ".into(),
            ],
            vec![
                "GP-1".into(),
                "Washer".into(),
                "Шайба".into(),
                "0".into(),
                "T1".into(),
                "".into(),
            ],
        ];
        let parsed = parse_base_update_rows(&rows).unwrap();
        assert_eq!(parsed[0].article, "GP-1");
        assert_eq!(parsed[0].unit_weight_kg, Some(0.0));
        assert_eq!(parsed[0].tnved_code.as_deref(), Some("T1"));

        let legacy = vec![
            vec![
                "Артикул".into(),
                "Английское".into(),
                "Русское".into(),
                "ТНВЭД".into(),
                "ОКТРУ".into(),
                "Вес".into(),
            ],
            vec![
                "GP-2".into(),
                "Bolt".into(),
                "Болт".into(),
                "T2".into(),
                "O2".into(),
                "1,25".into(),
            ],
        ];
        let parsed = parse_base_update_rows(&legacy).unwrap();
        assert_eq!(parsed[0].unit_weight_kg, Some(1.25));
        assert_eq!(parsed[0].tnved_code.as_deref(), Some("T2"));
    }

    #[test]
    fn identification_import_skips_header_missing_articles_and_duplicates() {
        let rows = vec![
            vec!["Артикул производителя".into(), "Название".into()],
            vec!["GP-1".into(), "Шайба".into()],
            vec!["gp-1".into(), "duplicate".into()],
            vec!["".into(), "без артикула".into()],
        ];
        let parsed = parse_identification_import_rows(&rows);
        assert_eq!(
            parsed,
            vec![IdentificationImportRow {
                article: "GP-1".into(),
                russian_name: "Шайба".into()
            }]
        );
    }
}
