use std::io::Cursor;

use crate::validation::{MAX_UPLOAD_BYTES, validate_upload};
use crate::{AppError, ErrorCode, Result};

pub fn validate_upload_content(
    filename: &str,
    content: &[u8],
    allowed_extensions: &[&str],
) -> Result<()> {
    let extension = std::path::Path::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");
    let extension = format!(".{}", extension.to_ascii_lowercase());
    if !allowed_extensions.contains(&extension.as_str()) {
        return Err(AppError::new(
            ErrorCode::UnsupportedFile,
            "Недопустимое расширение файла",
        ));
    }
    validate_upload(filename, content.len(), &extension)?;
    let valid_signature = match extension.as_str() {
        ".pdf" => content.starts_with(b"%PDF-"),
        ".jpg" | ".jpeg" => content.starts_with(&[0xff, 0xd8, 0xff]),
        ".png" => content.starts_with(b"\x89PNG\r\n\x1a\n"),
        ".doc" | ".xls" => content.starts_with(&[0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1]),
        ".docx" | ".xlsx" => validate_office_zip(content, &extension)?,
        _ => true,
    };
    if !valid_signature {
        return Err(AppError::new(
            ErrorCode::InvalidSignature,
            "Содержимое файла не соответствует расширению",
        ));
    }
    Ok(())
}

fn validate_office_zip(content: &[u8], extension: &str) -> Result<bool> {
    let mut archive = zip::ZipArchive::new(Cursor::new(content)).map_err(|_| {
        AppError::new(
            ErrorCode::InvalidSignature,
            "Файл не является корректным документом Office",
        )
    })?;
    if archive.len() > 5000 {
        return Err(AppError::new(
            ErrorCode::InvalidSignature,
            "Архив документа слишком велик",
        ));
    }
    let mut total = 0_u64;
    let mut content_types = false;
    let mut main_document = false;
    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|_| AppError::new(ErrorCode::InvalidSignature, "Архив документа повреждён"))?;
        total = total.saturating_add(entry.size());
        if total > 100 * 1024 * 1024 {
            return Err(AppError::new(
                ErrorCode::InvalidSignature,
                "Архив документа слишком велик",
            ));
        }
        let name = entry.name();
        content_types |= name == "[Content_Types].xml";
        main_document |= (extension == ".docx" && name == "word/document.xml")
            || (extension == ".xlsx" && name == "xl/workbook.xml");
    }
    Ok(content_types && main_document)
}

pub fn validate_document_upload(filename: &str, content: &[u8]) -> Result<()> {
    const EXTENSIONS: &[&str] = &[
        ".pdf", ".doc", ".docx", ".xls", ".xlsx", ".jpg", ".jpeg", ".png",
    ];
    if content.len() > MAX_UPLOAD_BYTES {
        return Err(AppError::new(
            ErrorCode::FileTooLarge,
            "Размер файла не должен превышать 25 МБ",
        ));
    }
    validate_upload_content(filename, content, EXTENSIONS)
}
