use serde_json::Value;

use crate::{formatting, validation};

fn fixtures() -> Value {
    serde_json::from_str(include_str!("../../tests/fixtures/business_golden.json"))
        .expect("synthetic OLD Python golden fixture parses")
}

#[test]
fn order_normalization_matches_python_reference_cases() {
    for case in fixtures()["order_cases"].as_array().unwrap() {
        assert_eq!(
            validation::normalize_order_update(&case["input"]).unwrap(),
            case["expected"],
        );
    }
}

#[test]
fn part_normalization_matches_python_reference_case() {
    let case = &fixtures()["part_cases"][0];
    assert_eq!(
        validation::normalize_part_update(&case["input"]).unwrap(),
        case["expected"],
    );
}

#[test]
fn date_and_money_formatting_match_python_reference() {
    let fixture = fixtures();
    for case in fixture["formats"].as_array().unwrap() {
        let date = case["date"].as_str().unwrap();
        assert_eq!(formatting::format_date_ru(date), case["ru"]);
        assert_eq!(
            formatting::format_date_ru_contract(date),
            case["ru_contract"]
        );
        assert_eq!(formatting::format_date_en(date), case["en"]);
        assert_eq!(
            formatting::format_date_en_contract(date),
            case["en_contract"]
        );
    }
    for case in fixture["money_words"].as_array().unwrap() {
        let amount = case["amount"].as_f64().unwrap();
        let (ru, en) = formatting::money_words(amount);
        assert_eq!(serde_json::json!([ru, en]), case["expected"]);
    }
    for case in fixture["filenames"].as_array().unwrap() {
        assert_eq!(
            formatting::safe_filename(case["input"].as_str().unwrap()),
            case["expected"].as_str().unwrap(),
        );
    }
}

#[test]
fn xlsx_import_matches_python_reference_workbook() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../tests/fixtures/base_update_synthetic.xlsx");
    let actual = crate::xlsx_import::import_base_update_xlsx(&path).unwrap();
    let expected: Value =
        serde_json::from_str(include_str!("../../tests/fixtures/xlsx_golden.json")).unwrap();
    assert_eq!(serde_json::to_value(actual).unwrap(), expected["rows"]);
}

#[test]
fn validation_accepts_zero_weight_and_rejects_non_finite_values() {
    let input = serde_json::json!({
        "name": "Заказ", "items": [{
            "order_item_id": 1, "quantity": 1, "unit_price_usd": 0, "unit_weight_kg": 0
        }]
    });
    let normalized = validation::normalize_order_update(&input).unwrap();
    assert_eq!(normalized["items"][0]["unit_weight_kg"], 0.0);
    assert_eq!(normalized["items"][0]["total_weight_kg"], 0.0);

    let invalid = serde_json::json!({
        "name": "Заказ", "items": [{
            "order_item_id": 1, "quantity": 1, "unit_price_usd": "NaN"
        }]
    });
    assert!(validation::normalize_order_update(&invalid).is_err());
}

#[test]
fn order_and_part_services_persist_normalized_values() {
    use rusqlite::Connection;
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(
        "CREATE TABLE clients(client_id INTEGER PRIMARY KEY);
         CREATE TABLE orders(order_id INTEGER PRIMARY KEY,name TEXT,order_date TEXT,client_id INTEGER,contract_number TEXT,contract_date TEXT,delivery_city TEXT,packing TEXT,total_price_usd REAL);
         CREATE TABLE order_items(order_item_id INTEGER PRIMARY KEY,order_id INTEGER,product_name TEXT,russian_name TEXT,quantity REAL,unit_price_usd REAL,total_price_usd REAL,unit_weight_kg REAL,total_weight_kg REAL,tnved_code TEXT,oktru_code TEXT);
         CREATE TABLE order_tasks(task_id INTEGER PRIMARY KEY,order_id INTEGER,title TEXT,is_completed INTEGER,completed_at TEXT);
         CREATE TABLE parts(part_id INTEGER PRIMARY KEY,article TEXT,original_name TEXT,russian_name TEXT,unit_weight_kg REAL,tnved_code TEXT,oktru_code TEXT,is_unconfirmed INTEGER);
         INSERT INTO clients VALUES (1);
         INSERT INTO orders VALUES (10,'Old',NULL,1,NULL,NULL,'Уральск','Коробка',5);
         INSERT INTO order_items VALUES (20,10,'Washer',NULL,1,5,5,NULL,NULL,NULL,NULL);
         INSERT INTO parts VALUES (30,'GP-1','Washer',NULL,NULL,NULL,NULL,1);"
    ).unwrap();

    let order = serde_json::json!({
        "name":"New","client_id":1,"items":[{
            "order_item_id":20,"product_name":"Washer","quantity":3,"unit_price_usd":7
        }],"tasks":[{"title":"Проверить","is_completed":true}]
    });
    let total = crate::services::update_order(&conn, 10, &order, "2026-12-04T10:00:00").unwrap();
    assert_eq!(total, 21.0);
    assert_eq!(
        conn.query_row("SELECT title FROM order_tasks WHERE order_id=10", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "Проверить"
    );

    crate::services::update_part(
        &conn,
        30,
        &serde_json::json!({
            "article":" GP-2 ","original_name":" Bolt ","unit_weight_kg":"1.5"
        }),
    )
    .unwrap();
    assert_eq!(
        conn.query_row("SELECT article FROM parts WHERE part_id=30", [], |r| r
            .get::<_, String>(
            0
        ))
        .unwrap(),
        "GP-2"
    );
}

#[test]
fn generated_docx_replaces_fields_expands_appendix_and_keeps_header_formatting() {
    use crate::document_models::{ClientDocumentData, DocumentItem, OrderDocumentData};
    use std::{
        fs,
        io::Read,
        time::{SystemTime, UNIX_EPOCH},
    };
    use zip::ZipArchive;

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let template = root.join("resources/DockGeneratorModule/contract_template.docx");
    let output = std::env::temp_dir().join(format!(
        "abn-contract-{}.docx",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let order = OrderDocumentData {
        contract_number: "KZ-26-01".into(),
        contract_date: "2026-09-22".into(),
        delivery_city: "Орал".into(),
        packing: "Коробка".into(),
    };
    let client = ClientDocumentData {
        name_ru: "ТОО Тест".into(),
        name_en: "Test LLP".into(),
        address_ru: "Адрес, Уральск".into(),
        address_en: "Uralsk address".into(),
        bin_ru: "БИН 123".into(),
        bin_en: "BIN 123".into(),
        bank_ru: "Банк\nСчет".into(),
        bank_en: "Bank\nAccount".into(),
    };
    let items = (0..20)
        .map(|index| DocumentItem {
            product_name: format!("Part {index}"),
            russian_name: Some(format!("Деталь {index}")),
            article: format!("P-{index}"),
            tnved_code: Some("123".into()),
            quantity: 2.0,
            unit_price_usd: 1.25,
            total_price_usd: 2.5,
            unit_weight_kg: Some(0.5),
        })
        .collect::<Vec<_>>();

    crate::documents_docx::generate_contract(&template, &order, &items, &client, &output).unwrap();
    if let Ok(destination) = std::env::var("ABN_EXPORT_CONTRACT") {
        fs::copy(&output, destination).unwrap();
    }
    let mut archive = ZipArchive::new(fs::File::open(&output).unwrap()).unwrap();
    let mut document = String::new();
    archive
        .by_name("word/document.xml")
        .unwrap()
        .read_to_string(&mut document)
        .unwrap();
    assert!(document.contains("KZ-26-01"));
    assert!(document.contains("Деталь 19"));
    assert!(document.contains("50.00 USD"));
    assert!(!document.contains("{{CLIENT_NAME_RU}}"));
    assert!(document.contains("w:keepLines"));
    assert!(document.contains("w:sz w:val=\"18\""));
    drop(archive);
    fs::remove_file(output).unwrap();
}

#[test]
fn generated_xlsx_documents_have_values_formulas_and_template_drawings() {
    use crate::document_models::{ClientDocumentData, DocumentItem, OrderDocumentData};
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };
    use zip::ZipArchive;

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let templates = root.join("resources/DockGeneratorModule");
    let suffix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let invoice = std::env::temp_dir().join(format!("abn-invoice-{suffix}.xlsx"));
    let packing = std::env::temp_dir().join(format!("abn-packing-{suffix}.xlsx"));
    let order = OrderDocumentData {
        contract_number: "KZ-26-01".into(),
        contract_date: "2026-09-22".into(),
        delivery_city: "Орал".into(),
        packing: "Ящик".into(),
    };
    let client = ClientDocumentData {
        name_ru: "ТОО Тест".into(),
        name_en: "Test LLP".into(),
        address_ru: "Адрес".into(),
        address_en: "Address".into(),
        bin_ru: "БИН 123".into(),
        bin_en: "BIN 123".into(),
        bank_ru: String::new(),
        bank_en: String::new(),
    };
    let items = vec![DocumentItem {
        product_name: "Bolt".into(),
        russian_name: Some("Болт".into()),
        article: "B-1".into(),
        tnved_code: Some("7318".into()),
        quantity: 2.0,
        unit_price_usd: 10.125,
        total_price_usd: 20.25,
        unit_weight_kg: Some(0.4),
    }];

    crate::documents_xlsx::generate_invoice(&templates, &order, &items, &client, &invoice).unwrap();
    crate::documents_xlsx::generate_packing_list(&templates, &order, &items, &client, &packing)
        .unwrap();
    if let Ok(destination) = std::env::var("ABN_EXPORT_INVOICE") {
        fs::copy(&invoice, destination).unwrap();
    }
    if let Ok(destination) = std::env::var("ABN_EXPORT_PACKING") {
        fs::copy(&packing, destination).unwrap();
    }
    for path in [&invoice, &packing] {
        let mut archive = ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
        assert!(
            archive
                .file_names()
                .any(|name| name.starts_with("xl/drawings/"))
        );
        assert!(
            archive
                .file_names()
                .any(|name| name == "xl/worksheets/_rels/sheet1.xml.rels")
        );
    }
    let invoice_book = umya_spreadsheet::reader::xlsx::read(&invoice).unwrap();
    let invoice_sheet = invoice_book.sheet(0).unwrap();
    assert_eq!(invoice_sheet.cell("B16").unwrap().get_value(), "Болт");
    assert_eq!(invoice_sheet.cell("G16").unwrap().get_formula(), "E16*F16");
    assert_eq!(
        invoice_sheet.cell("G84").unwrap().get_formula(),
        "SUM(G16:G83)"
    );
    let packing_book = umya_spreadsheet::reader::xlsx::read(&packing).unwrap();
    let packing_sheet = packing_book.sheet(0).unwrap();
    assert_eq!(packing_sheet.cell("D16").unwrap().get_value(), "Ящик");
    assert_eq!(packing_sheet.cell("G16").unwrap().get_formula(), "E16*F16");
    assert_eq!(
        packing_sheet.cell("A85").unwrap().get_value(),
        "Вес брутто, кг. / Gross weight, kg: не указан"
    );
    fs::remove_file(invoice).unwrap();
    fs::remove_file(packing).unwrap();
}
