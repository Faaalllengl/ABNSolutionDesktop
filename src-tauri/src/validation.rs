use chrono::NaiveDate;
use serde_json::{Map, Value, json};

use crate::{AppError, Result};

pub const MAX_UPLOAD_BYTES: usize = 25 * 1024 * 1024;

fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(v)) => *v,
        Some(Value::Number(v)) => v.as_f64().unwrap_or(0.0) != 0.0,
        Some(Value::String(v)) => !v.is_empty(),
        Some(Value::Array(v)) => !v.is_empty(),
        Some(Value::Object(v)) => !v.is_empty(),
    }
}

fn python_string(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        Some(Value::Bool(true)) => "True".into(),
        Some(Value::Bool(false)) => "False".into(),
        Some(Value::String(s)) => s.clone(),
        Some(v) => v.to_string(),
    }
}

fn optional_text(value: Option<&Value>, default: &str) -> String {
    let Some(value) = value else {
        return default.trim().to_owned();
    };
    if value.is_null() {
        String::new()
    } else {
        python_string(Some(value)).trim().to_owned()
    }
}

fn require_text(payload: &Map<String, Value>, key: &str, label: &str) -> Result<String> {
    let value = if truthy(payload.get(key)) {
        python_string(payload.get(key))
    } else {
        String::new()
    };
    let value = value.trim().to_owned();
    if value.is_empty() {
        return Err(AppError::validation(format!("Поле «{label}» обязательно")));
    }
    Ok(value)
}

fn number(value: Option<&Value>, field: &str, minimum: Option<f64>) -> Result<f64> {
    let parsed = match value {
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::Bool(v)) => Some(if *v { 1.0 } else { 0.0 }),
        Some(Value::String(s)) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
    .ok_or_else(|| AppError::validation(format!("Поле «{field}» должно быть числом")))?;
    if !parsed.is_finite() {
        return Err(AppError::validation(format!(
            "Поле «{field}» должно быть конечным числом"
        )));
    }
    if let Some(minimum) = minimum
        && parsed < minimum {
            return Err(AppError::validation(format!(
                "Поле «{field}» должно быть не меньше {minimum}"
            )));
        }
    Ok(parsed)
}

fn optional_number(value: Option<&Value>, field: &str, minimum: f64) -> Result<Option<f64>> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if s.is_empty() => Ok(None),
        Some(_) => number(value, field, Some(minimum)).map(Some),
    }
}

pub fn validate_iso_date(
    value: Option<&Value>,
    field: &str,
    required: bool,
) -> Result<Option<String>> {
    let text = value
        .map(|v| {
            if v.is_null() {
                String::new()
            } else {
                python_string(Some(v))
            }
        })
        .unwrap_or_default();
    let text = text.trim();
    if text.is_empty() {
        return if required {
            Err(AppError::validation(format!("Поле «{field}» обязательно")))
        } else {
            Ok(None)
        };
    }
    let valid = NaiveDate::parse_from_str(text, "%Y-%m-%d").is_ok()
        || (text.len() == 8 && NaiveDate::parse_from_str(text, "%Y%m%d").is_ok())
        || (text.contains("-W") && NaiveDate::parse_from_str(text, "%G-W%V-%u").is_ok());
    if !valid {
        return Err(AppError::validation(format!(
            "Поле «{field}» должно быть датой в формате ГГГГ-ММ-ДД"
        )));
    }
    Ok(Some(text.to_owned()))
}

fn as_positive_id(value: Option<&Value>) -> Result<Option<i64>> {
    if !truthy(value) {
        return Ok(None);
    }
    let parsed = match value {
        Some(Value::Number(n)) => n.as_i64(),
        Some(Value::Bool(v)) => Some(if *v { 1 } else { 0 }),
        Some(Value::String(s)) => s.parse::<i64>().ok(),
        _ => None,
    }
    .ok_or_else(|| AppError::validation("Клиент указан некорректно"))?;
    if parsed <= 0 {
        return Err(AppError::validation("Клиент указан некорректно"));
    }
    Ok(Some(parsed))
}

pub fn normalize_order_update(payload: &Value) -> Result<Value> {
    let object = payload
        .as_object()
        .ok_or_else(|| AppError::validation("Ожидался JSON-объект заказа"))?;
    let client_id = as_positive_id(object.get("client_id"))?;
    let items = object.get("items").cloned().unwrap_or_else(|| json!([]));
    let tasks = object.get("tasks").cloned().unwrap_or_else(|| json!([]));
    let items = items
        .as_array()
        .ok_or_else(|| AppError::validation("Позиции и задачи должны быть массивами"))?;
    let tasks = tasks
        .as_array()
        .ok_or_else(|| AppError::validation("Позиции и задачи должны быть массивами"))?;

    let mut normalized_items = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let item = item.as_object().ok_or_else(|| {
            AppError::validation(format!("Позиция №{} имеет неверный формат", index + 1))
        })?;
        let id_value = item.get("order_item_id");
        let id = match id_value {
            Some(Value::Number(n)) => n.as_i64(),
            Some(Value::String(s)) => s.parse::<i64>().ok(),
            Some(Value::Bool(v)) => Some(if *v { 1 } else { 0 }),
            _ => None,
        }
        .ok_or_else(|| {
            AppError::validation(format!(
                "Позиция №{} не содержит корректный идентификатор",
                index + 1
            ))
        })?;
        let quantity = number(
            item.get("quantity"),
            &format!("Количество позиции №{}", index + 1),
            Some(0.000001),
        )?;
        let unit_price = number(
            item.get("unit_price_usd"),
            &format!("Цена позиции №{}", index + 1),
            Some(0.0),
        )?;
        let unit_weight = optional_number(
            item.get("unit_weight_kg"),
            &format!("Вес позиции №{}", index + 1),
            0.0,
        )?;
        let total_price = crate::formatting::python_round(quantity * unit_price, 2);
        let total_weight = unit_weight.map(|v| crate::formatting::python_round(quantity * v, 3));
        let russian_name = optional_text(item.get("russian_name"), "");
        let product_name = optional_text(item.get("product_name"), "");
        let tnved = optional_text(item.get("tnved_code"), "");
        let oktru = optional_text(item.get("oktru_code"), "");
        normalized_items.push(json!({
            "order_item_id": id,
            "product_name": product_name,
            "russian_name": if russian_name.is_empty() { Value::Null } else { json!(russian_name) },
            "quantity": quantity,
            "unit_price_usd": unit_price,
            "total_price_usd": total_price,
            "unit_weight_kg": unit_weight,
            "total_weight_kg": total_weight,
            "tnved_code": if tnved.is_empty() { Value::Null } else { json!(tnved) },
            "oktru_code": if oktru.is_empty() { Value::Null } else { json!(oktru) }
        }));
    }

    let mut normalized_tasks = Vec::new();
    for (index, task) in tasks.iter().enumerate() {
        let task = task.as_object().ok_or_else(|| {
            AppError::validation(format!("Задача №{} имеет неверный формат", index + 1))
        })?;
        let title = optional_text(task.get("title"), "");
        if !title.is_empty() {
            normalized_tasks
                .push(json!({"title": title, "is_completed": truthy(task.get("is_completed"))}));
        }
    }
    let order_date = validate_iso_date(object.get("order_date"), "Дата заказа", false)?;
    let contract_date = validate_iso_date(object.get("contract_date"), "Дата контракта", false)?;
    let contract_number = optional_text(object.get("contract_number"), "");
    let delivery_city = optional_text(object.get("delivery_city"), "");
    let packing = optional_text(object.get("packing"), "");
    Ok(json!({
        "name": require_text(object, "name", "Название")?,
        "order_date": order_date,
        "client_id": client_id,
        "contract_number": if contract_number.is_empty() { Value::Null } else { json!(contract_number) },
        "contract_date": contract_date,
        "delivery_city": if delivery_city.is_empty() { "Уральск" } else { &delivery_city },
        "packing": if packing.is_empty() { "Коробка" } else { &packing },
        "items": normalized_items,
        "tasks": normalized_tasks
    }))
}

pub fn normalize_part_update(payload: &Value) -> Result<Value> {
    let object = payload
        .as_object()
        .ok_or_else(|| AppError::validation("Ожидался JSON-объект детали"))?;
    let article = require_text(object, "article", "Артикул")?;
    let original_name = require_text(object, "original_name", "Английское название")?;
    let russian_name = optional_text(object.get("russian_name"), "");
    let tnved = optional_text(object.get("tnved_code"), "");
    let oktru = optional_text(object.get("oktru_code"), "");
    Ok(json!({
        "article": article,
        "original_name": original_name,
        "russian_name": if russian_name.is_empty() { Value::Null } else { json!(russian_name) },
        "unit_weight_kg": optional_number(object.get("unit_weight_kg"), "Вес, кг", 0.0)?,
        "tnved_code": if tnved.is_empty() { Value::Null } else { json!(tnved) },
        "oktru_code": if oktru.is_empty() { Value::Null } else { json!(oktru) },
        "is_unconfirmed": i32::from(truthy(object.get("is_unconfirmed")))
    }))
}

pub fn validate_upload(filename: &str, content_length: usize, extension: &str) -> Result<()> {
    let actual = std::path::Path::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");
    if filename.is_empty() || format!(".{}", actual.to_lowercase()) != extension {
        return Err(AppError::validation(format!(
            "Ожидается файл формата {extension}"
        )));
    }
    if content_length > MAX_UPLOAD_BYTES {
        return Err(AppError::validation(format!(
            "Размер файла не должен превышать {} МБ",
            MAX_UPLOAD_BYTES / (1024 * 1024)
        )));
    }
    Ok(())
}
