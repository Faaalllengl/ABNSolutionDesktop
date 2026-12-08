use rusqlite::{Connection, params};
use serde_json::Value;

use crate::validation::{normalize_order_update, normalize_part_update};
use crate::{AppError, Result};

fn text_or_null(value: Option<&Value>) -> Option<String> {
    value.and_then(Value::as_str).map(str::to_owned)
}

fn number_or_null(value: Option<&Value>) -> Option<f64> {
    value.and_then(Value::as_f64)
}

pub fn update_order(
    conn: &Connection,
    order_id: i64,
    payload: &Value,
    completed_at: &str,
) -> Result<f64> {
    let normalized = normalize_order_update(payload)?;
    let order = normalized
        .as_object()
        .expect("normalized order is an object");
    if conn
        .query_row("SELECT 1 FROM orders WHERE order_id=?1", [order_id], |_| {
            Ok(())
        })
        .is_err()
    {
        return Err(AppError::not_found("Заказ не найден"));
    }
    let client_id = order.get("client_id").and_then(Value::as_i64);
    if let Some(client_id) = client_id
        && conn
            .query_row(
                "SELECT 1 FROM clients WHERE client_id=?1",
                [client_id],
                |_| Ok(()),
            )
            .is_err()
        {
            return Err(AppError::validation("Выбранный клиент не найден"));
        }
    conn.execute(
        "UPDATE orders SET name=?1, order_date=?2, client_id=?3, contract_number=?4, contract_date=?5, delivery_city=?6, packing=?7 WHERE order_id=?8",
        params![
            order["name"].as_str(),
            text_or_null(order.get("order_date")),
            client_id,
            text_or_null(order.get("contract_number")),
            text_or_null(order.get("contract_date")),
            order["delivery_city"].as_str(),
            order["packing"].as_str(),
            order_id
        ],
    )?;
    let supports_part_links = {
        let mut statement = conn.prepare("PRAGMA table_info(order_items)")?;
        statement
            .query_map([], |row| row.get::<_, String>(1))?
            .collect::<std::result::Result<Vec<_>, _>>()?
            .iter()
            .any(|column| column == "part_id")
    };
    for item in order["items"].as_array().expect("normalized items array") {
        let item_id = item["order_item_id"].as_i64().expect("normalized item id");
        let part_id: Option<i64> = if supports_part_links {
            conn.query_row(
                "SELECT part_id FROM order_items WHERE order_item_id=?1 AND order_id=?2",
                params![item_id, order_id],
                |row| row.get(0),
            )?
        } else {
            None
        };
        if let Some(part_id) = part_id {
            if item["product_name"].as_str().unwrap_or("").trim().is_empty() {
                return Err(AppError::validation("Английское название запчасти не может быть пустым"));
            }
            conn.execute(
                "UPDATE parts SET original_name=?1,russian_name=?2,unit_weight_kg=?3,tnved_code=?4,oktru_code=?5 WHERE part_id=?6",
                params![
                    item["product_name"].as_str(),
                    text_or_null(item.get("russian_name")),
                    number_or_null(item.get("unit_weight_kg")),
                    text_or_null(item.get("tnved_code")),
                    text_or_null(item.get("oktru_code")),
                    part_id
                ],
            )?;
        }
        conn.execute(
            "UPDATE order_items SET product_name=?1, russian_name=?2, quantity=?3, unit_price_usd=?4, total_price_usd=?5, unit_weight_kg=?6, total_weight_kg=?7, tnved_code=?8, oktru_code=?9 WHERE order_item_id=?10 AND order_id=?11",
            params![
                item["product_name"].as_str(),
                text_or_null(item.get("russian_name")),
                item["quantity"].as_f64(),
                item["unit_price_usd"].as_f64(),
                item["total_price_usd"].as_f64(),
                number_or_null(item.get("unit_weight_kg")),
                number_or_null(item.get("total_weight_kg")),
                text_or_null(item.get("tnved_code")),
                text_or_null(item.get("oktru_code")),
                item_id,
                order_id,
            ],
        )?;
    }
    conn.execute("DELETE FROM order_tasks WHERE order_id=?1", [order_id])?;
    for task in order["tasks"].as_array().expect("normalized tasks array") {
        let done = task["is_completed"].as_bool().unwrap_or(false);
        conn.execute(
            "INSERT INTO order_tasks (order_id,title,is_completed,completed_at) VALUES (?1,?2,?3,?4)",
            params![order_id, task["title"].as_str(), i32::from(done), if done { Some(completed_at) } else { None }],
        )?;
    }
    conn.execute(
        "UPDATE orders SET total_price_usd=(SELECT COALESCE(SUM(total_price_usd),0) FROM order_items WHERE order_id=?1) WHERE order_id=?1",
        [order_id],
    )?;
    let total = conn.query_row(
        "SELECT total_price_usd FROM orders WHERE order_id=?1",
        [order_id],
        |row| row.get(0),
    )?;
    Ok(total)
}

pub fn update_part(conn: &Connection, part_id: i64, payload: &Value) -> Result<()> {
    let normalized = normalize_part_update(payload)?;
    if conn
        .query_row(
            "SELECT 1 FROM parts WHERE part_id=?1",
            [part_id],
            |_| Ok(()),
        )
        .is_err()
    {
        return Err(AppError::not_found("Деталь не найдена"));
    }
    conn.execute(
        "UPDATE parts SET article=?1, original_name=?2, russian_name=?3, unit_weight_kg=?4, tnved_code=?5, oktru_code=?6, is_unconfirmed=?7 WHERE part_id=?8",
        params![
            normalized["article"].as_str(),
            normalized["original_name"].as_str(),
            text_or_null(normalized.get("russian_name")),
            number_or_null(normalized.get("unit_weight_kg")),
            text_or_null(normalized.get("tnved_code")),
            text_or_null(normalized.get("oktru_code")),
            normalized["is_unconfirmed"].as_i64(),
            part_id
        ],
    )?;
    Ok(())
}
