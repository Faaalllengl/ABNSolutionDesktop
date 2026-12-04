use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

use umya_spreadsheet::Worksheet;

use crate::document_models::{ClientDocumentData, DocumentItem, OrderDocumentData};
use crate::{AppError, ErrorCode, Result};

fn spreadsheet_error() -> AppError {
    AppError::new(ErrorCode::Io, "Не удалось сформировать XLSX-документ")
}

fn cell_text(sheet: &mut Worksheet, address: &str, value: impl AsRef<str>) {
    sheet.cell_mut(address).set_value_string(value.as_ref());
}

fn cell_number(sheet: &mut Worksheet, address: &str, value: f64) {
    sheet.cell_mut(address).set_value_number(value);
}

fn item_name(item: &DocumentItem) -> &str {
    item.russian_name
        .as_deref()
        .filter(|value| !value.is_empty())
        .unwrap_or(&item.product_name)
}

fn city(order: &OrderDocumentData) -> String {
    let city = order.delivery_city.trim();
    if city.is_empty() {
        "Уральск".into()
    } else {
        city.to_owned()
    }
}

fn order_number(order: &OrderDocumentData) -> String {
    format!("GOLMAX {}", order.contract_number)
}

fn date_ru(order: &OrderDocumentData) -> String {
    crate::formatting::format_date_ru(&order.contract_date)
}

fn date_en(order: &OrderDocumentData) -> String {
    crate::formatting::format_date_en(&order.contract_date)
}

fn remove_merges(sheet: &mut Worksheet, ranges: &[&str]) {
    sheet
        .merge_cells_mut()
        .retain(|range| !ranges.contains(&range.range().as_str()));
}

fn prepare_item_rows(sheet: &mut Worksheet, count: usize) -> u32 {
    const FIRST: u32 = 16;
    const CAPACITY: usize = 68;
    if count > CAPACITY {
        let extra = (count - CAPACITY) as u32;
        sheet.insert_new_row(FIRST + CAPACITY as u32, extra);
        let last = FIRST + CAPACITY as u32 - 1;
        for row in FIRST + CAPACITY as u32..FIRST + CAPACITY as u32 + extra {
            for column in 1..=7 {
                let source = format!("{}{}", column_name(column), last);
                let target = format!("{}{}", column_name(column), row);
                let style = sheet
                    .cell(&source[..])
                    .map(|cell| cell.get_style().clone())
                    .unwrap_or_default();
                sheet.cell_mut(&target[..]).set_style(style);
                let height = sheet
                    .get_row_dimension(&last)
                    .map(|dimension| dimension.get_height())
                    .unwrap_or(0.0);
                if height > 0.0 {
                    sheet.row_dimension_mut(row).set_height(height);
                }
            }
        }
    }
    if count > CAPACITY {
        FIRST + count as u32
    } else {
        FIRST + CAPACITY as u32
    }
}

fn column_name(mut column: u32) -> String {
    let mut name = String::new();
    while column > 0 {
        let rem = ((column - 1) % 26) as u8;
        name.insert(0, char::from(b'A' + rem));
        column = (column - 1) / 26;
    }
    name
}

fn clear_item_rows(sheet: &mut Worksheet, count: usize, keep_column: Option<u32>) {
    for row in 16 + count as u32..84 {
        for column in 1..=7 {
            if Some(column) == keep_column {
                continue;
            }
            sheet
                .cell_mut(format!("{}{}", column_name(column), row))
                .set_value("");
        }
    }
}

fn preserve_xlsx_drawings(template: &Path, output: &Path) -> Result<()> {
    let mut source = zip::ZipArchive::new(File::open(template).map_err(|_| spreadsheet_error())?)
        .map_err(|_| spreadsheet_error())?;
    let mut current = zip::ZipArchive::new(File::open(output).map_err(|_| spreadsheet_error())?)
        .map_err(|_| spreadsheet_error())?;
    let preserved_names = source
        .file_names()
        .filter(|name| {
            name.starts_with("xl/drawings/") || *name == "xl/worksheets/_rels/sheet1.xml.rels"
        })
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let mut preserved = std::collections::HashMap::new();
    for name in preserved_names {
        let mut entry = source.by_name(&name).map_err(|_| spreadsheet_error())?;
        let mut bytes = Vec::new();
        entry
            .read_to_end(&mut bytes)
            .map_err(|_| spreadsheet_error())?;
        preserved.insert(name, bytes);
    }
    let temp = output.with_extension("drawing-temp.xlsx");
    let mut rebuilt = zip::ZipWriter::new(File::create(&temp).map_err(|_| spreadsheet_error())?);
    for index in 0..current.len() {
        let mut entry = current.by_index(index).map_err(|_| spreadsheet_error())?;
        let name = entry.name().to_owned();
        if preserved.contains_key(&name) {
            continue;
        }
        let options =
            zip::write::SimpleFileOptions::default().compression_method(entry.compression());
        rebuilt
            .start_file(name, options)
            .map_err(|_| spreadsheet_error())?;
        std::io::copy(&mut entry, &mut rebuilt).map_err(|_| spreadsheet_error())?;
    }
    for (name, bytes) in preserved {
        rebuilt
            .start_file(name, zip::write::SimpleFileOptions::default())
            .map_err(|_| spreadsheet_error())?;
        rebuilt.write_all(&bytes).map_err(|_| spreadsheet_error())?;
    }
    rebuilt.finish().map_err(|_| spreadsheet_error())?;
    std::fs::rename(&temp, output).map_err(|_| spreadsheet_error())?;
    Ok(())
}

pub fn generate_invoice(
    template_dir: &Path,
    order: &OrderDocumentData,
    items: &[DocumentItem],
    client: &ClientDocumentData,
    output: &Path,
) -> Result<()> {
    let template = template_dir.join("invoice_template.xlsx");
    let mut workbook =
        umya_spreadsheet::reader::xlsx::read(&template).map_err(|_| spreadsheet_error())?;
    let sheet = workbook
        .get_sheet_mut(&0)
        .map_err(|_| spreadsheet_error())?;
    remove_merges(sheet, &["A84:F84"]);
    let total_row = prepare_item_rows(sheet, items.len());
    clear_item_rows(sheet, items.len(), None);
    sheet.add_merge_cells(format!("A{total_row}:F{total_row}"));
    let number = order_number(order);
    let date_ru = date_ru(order);
    let date_en = date_en(order);
    let city = city(order);
    cell_text(sheet, "B6", &client.name_ru);
    cell_text(sheet, "B7", &client.address_ru);
    cell_text(sheet, "B8", &client.bin_ru);
    cell_text(sheet, "D6", &client.name_en);
    cell_text(sheet, "D7", &client.address_en);
    cell_text(sheet, "D8", &client.bin_en);
    cell_text(
        sheet,
        "D10",
        format!("ИНВОЙС/INVOICE №{number} от {date_ru}"),
    );
    cell_text(sheet, "B11", format!("DAP г.{city}, Республика Казахстан."));
    cell_text(
        sheet,
        "D11",
        format!(
            "к Контракту №{} от {date_ru} г., между Golmax Inc. и {}",
            order.contract_number, client.name_ru
        ),
    );
    cell_text(
        sheet,
        "D13",
        format!(
            "to the Contract #{} dated {date_en}, between Golmax Inc. and {}",
            order.contract_number, client.name_en
        ),
    );
    for (index, item) in items.iter().enumerate() {
        let row = 16 + index as u32;
        cell_number(sheet, &format!("A{row}"), (index + 1) as f64);
        cell_text(sheet, &format!("B{row}"), item_name(item));
        cell_text(sheet, &format!("C{row}"), &item.article);
        cell_text(
            sheet,
            &format!("D{row}"),
            item.tnved_code.as_deref().unwrap_or(""),
        );
        cell_number(sheet, &format!("E{row}"), item.quantity);
        cell_number(
            sheet,
            &format!("F{row}"),
            crate::formatting::python_round(item.unit_price_usd, 2),
        );
        sheet
            .cell_mut(format!("G{row}"))
            .set_formula(format!("E{row}*F{row}"));
    }
    cell_text(
        sheet,
        &format!("A{total_row}"),
        format!("Итого стоимость DAP Казахстан, {city}"),
    );
    sheet
        .cell_mut(format!("G{total_row}"))
        .set_formula(format!("SUM(G16:G{})", total_row - 1));
    umya_spreadsheet::writer::xlsx::write(&workbook, output).map_err(|_| spreadsheet_error())?;
    preserve_xlsx_drawings(&template, output)
}

pub fn generate_packing_list(
    template_dir: &Path,
    order: &OrderDocumentData,
    items: &[DocumentItem],
    client: &ClientDocumentData,
    output: &Path,
) -> Result<()> {
    let template = template_dir.join("packing_list_template.xlsx");
    let mut workbook =
        umya_spreadsheet::reader::xlsx::read(&template).map_err(|_| spreadsheet_error())?;
    let sheet = workbook
        .get_sheet_mut(&0)
        .map_err(|_| spreadsheet_error())?;
    remove_merges(sheet, &["D16:D83", "A84:F84", "A85:G85"]);
    let total_row = prepare_item_rows(sheet, items.len());
    clear_item_rows(sheet, items.len(), Some(4));
    let gross_row = total_row + 1;
    // The legacy generator keeps the packing description merged through the
    // full template item area, even when the current order has fewer items.
    sheet.add_merge_cells("D16:D83".to_owned());
    sheet.add_merge_cells(format!("A{total_row}:F{total_row}"));
    sheet.add_merge_cells(format!("A{gross_row}:G{gross_row}"));
    let number = order_number(order);
    let date_ru = date_ru(order);
    let date_en = date_en(order);
    let city = city(order);
    cell_text(sheet, "B6", &client.name_ru);
    cell_text(sheet, "B7", &client.address_ru);
    cell_text(sheet, "B8", &client.bin_ru);
    cell_text(sheet, "C6", &client.name_en);
    cell_text(sheet, "C7", &client.address_en);
    cell_text(sheet, "C8", &client.bin_en);
    cell_text(
        sheet,
        "C10",
        format!("УПАКОВОЧНЫЙ ЛИСТ/PACKING LIST №{number} от {date_ru}"),
    );
    cell_text(sheet, "B11", format!("DAP г.{city}, Республика Казахстан."));
    cell_text(
        sheet,
        "C11",
        format!(
            "к Контракту №{} от {date_ru} г., между Golmax Inc. и {}",
            order.contract_number, client.name_ru
        ),
    );
    cell_text(
        sheet,
        "C13",
        format!(
            "to the Contract #{} dated {date_en}, between Golmax Inc. and {}",
            order.contract_number, client.name_en
        ),
    );
    cell_text(
        sheet,
        "D16",
        if order.packing.trim().is_empty() {
            "Коробка"
        } else {
            order.packing.trim()
        },
    );
    for (index, item) in items.iter().enumerate() {
        let row = 16 + index as u32;
        cell_number(sheet, &format!("A{row}"), (index + 1) as f64);
        cell_text(sheet, &format!("B{row}"), item_name(item));
        cell_text(
            sheet,
            &format!("C{row}"),
            item.tnved_code.as_deref().unwrap_or(""),
        );
        cell_number(sheet, &format!("E{row}"), item.quantity);
        if let Some(weight) = item.unit_weight_kg {
            cell_number(sheet, &format!("F{row}"), weight);
        } else {
            sheet.cell_mut(format!("F{row}")).set_value("");
        }
        sheet
            .cell_mut(format!("G{row}"))
            .set_formula(format!("E{row}*F{row}"));
    }
    cell_text(
        sheet,
        &format!("A{total_row}"),
        "Вес нетто, кг. / Net weight, kg:",
    );
    sheet
        .cell_mut(format!("G{total_row}"))
        .set_formula(format!("SUM(G16:G{})", total_row - 1));
    cell_text(
        sheet,
        &format!("A{gross_row}"),
        "Вес брутто, кг. / Gross weight, kg: не указан",
    );
    umya_spreadsheet::writer::xlsx::write(&workbook, output).map_err(|_| spreadsheet_error())?;
    preserve_xlsx_drawings(&template, output)
}

pub fn create_base_update_workbook(
    rows: &[crate::xlsx_import::BaseUpdateRow],
    output: &Path,
) -> Result<()> {
    use umya_spreadsheet::{Color, PatternValues};
    let mut workbook = umya_spreadsheet::new_file();
    let sheet = workbook
        .get_sheet_mut(&0)
        .map_err(|_| spreadsheet_error())?;
    sheet.set_name("База запчастей");
    let headers = [
        "Артикул",
        "Английское название",
        "Русское название",
        "Вес, кг",
        "ТН ВЭД",
        "ОКТРУ",
    ];
    for (index, value) in headers.iter().enumerate() {
        let address = format!("{}1", column_name(index as u32 + 1));
        let cell = sheet.cell_mut(&address[..]);
        cell.set_value(*value);
        cell.get_style_mut().get_font_mut().set_bold(true);
        cell.get_style_mut()
            .get_font_mut()
            .get_color_mut()
            .set_argb_str("FFFFFFFF");
        let fill = cell.get_style_mut().get_fill_mut().get_pattern_fill_mut();
        fill.set_pattern_type(PatternValues::Solid);
        fill.set_foreground_color(Color::default().set_argb_str("FF1F4E78").clone());
    }
    for (index, row) in rows.iter().enumerate() {
        let number = index as u32 + 2;
        let values = [
            row.article.clone(),
            row.original_name.clone().unwrap_or_default(),
            row.russian_name.clone().unwrap_or_default(),
            row.unit_weight_kg
                .map(|v| v.to_string())
                .unwrap_or_default(),
            row.tnved_code.clone().unwrap_or_default(),
            row.oktru_code.clone().unwrap_or_default(),
        ];
        for (column, value) in values.iter().enumerate() {
            sheet
                .cell_mut(format!("{}{}", column_name(column as u32 + 1), number))
                .set_value(value);
        }
    }
    if let Some(view) = sheet.sheet_views_mut().sheet_view_list_mut().first_mut() {
        view.set_top_left_cell("A2");
    }
    sheet.set_auto_filter(format!("A1:F{}", rows.len() + 1));
    for (column, width) in ["20", "42", "42", "12", "18", "24"].iter().enumerate() {
        sheet
            .column_dimension_mut(&column_name(column as u32 + 1))
            .set_width(width.parse().unwrap_or(12.0));
    }
    umya_spreadsheet::writer::xlsx::write(&workbook, output).map_err(|_| spreadsheet_error())
}
