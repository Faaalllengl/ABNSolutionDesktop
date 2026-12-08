use std::path::PathBuf;

use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};
use tauri::State;

use crate::{AppError, ErrorCode, Result, app_state::AppState, models::*};

fn open_db(path: &PathBuf) -> Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch("PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000;")?;
    Ok(conn)
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|_| AppError::new(ErrorCode::Internal, "Не удалось выполнить операцию"))?
}

fn optional_string(row: &rusqlite::Row<'_>, index: usize) -> rusqlite::Result<Option<String>> {
    row.get(index)
}

fn part_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<PartDto> {
    Ok(PartDto {
        part_id: row.get(0)?,
        supplier_id: row.get(1)?,
        supplier_name: optional_string(row, 2)?,
        article: row.get(3)?,
        original_name: row.get(4)?,
        russian_name: row.get(5)?,
        unit_weight_kg: row.get(6)?,
        tnved_code: row.get(7)?,
        oktru_code: row.get(8)?,
        is_unconfirmed: row.get::<_, i64>(9)? != 0,
        requires_identification_act: row.get::<_, i64>(10)? != 0,
        identification_act_names: row.get(11)?,
    })
}

fn find_parts(conn: &Connection, query: &str) -> Result<Vec<PartDto>> {
    let needle = format!("%{}%", query.trim());
    let mut stmt = conn.prepare(
        "SELECT p.part_id,p.supplier_id,s.name,p.article,p.original_name,p.russian_name,p.unit_weight_kg,p.tnved_code,p.oktru_code,p.is_unconfirmed,p.requires_identification_act,COALESCE((SELECT group_concat(a.name, ', ') FROM identification_act_parts iap JOIN identification_acts a USING(act_id) WHERE iap.part_id=p.part_id),'') FROM parts p JOIN suppliers s USING(supplier_id) WHERE ?1='' OR p.article LIKE ?2 OR p.original_name LIKE ?2 OR COALESCE(p.russian_name,'') LIKE ?2 ORDER BY p.article COLLATE NOCASE LIMIT 500")?;
    Ok(stmt
        .query_map(params![query.trim(), needle], part_from_row)?
        .collect::<std::result::Result<_, _>>()?)
}

fn order_by_id(conn: &Connection, order_id: i64) -> Result<OrderDto> {
    let head = conn.query_row(
        "SELECT o.order_id,o.order_number,o.name,o.order_date,o.added_at,o.client_id,COALESCE(o.contract_number,''),COALESCE(o.contract_date,''),o.delivery_city,o.packing,s.name,o.total_price_usd,o.folder_path FROM orders o JOIN suppliers s USING(supplier_id) WHERE o.order_id=?1",
        [order_id], |r| Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,Option<String>>(3)?,r.get::<_,String>(4)?,r.get::<_,Option<i64>>(5)?,r.get::<_,String>(6)?,r.get::<_,String>(7)?,r.get::<_,String>(8)?,r.get::<_,String>(9)?,r.get::<_,String>(10)?,r.get::<_,f64>(11)?,r.get::<_,Option<String>>(12)?))
    ).optional()?.ok_or_else(|| AppError::not_found("Заказ не найден"))?;

    let mut items_stmt = conn.prepare("SELECT oi.order_item_id,oi.line_number,oi.part_id,CASE WHEN p.part_id IS NOT NULL THEN p.original_name ELSE oi.product_name END,CASE WHEN p.part_id IS NOT NULL THEN p.russian_name ELSE oi.russian_name END,CASE WHEN p.part_id IS NOT NULL THEN p.article ELSE oi.article END,oi.quantity,oi.unit_price_usd,oi.total_price_usd,CASE WHEN p.part_id IS NOT NULL THEN p.unit_weight_kg ELSE oi.unit_weight_kg END,CASE WHEN p.part_id IS NOT NULL THEN COALESCE(ROUND(oi.quantity*p.unit_weight_kg,3),0) ELSE oi.total_weight_kg END,CASE WHEN p.part_id IS NOT NULL THEN p.tnved_code ELSE oi.tnved_code END,CASE WHEN p.part_id IS NOT NULL THEN p.oktru_code ELSE oi.oktru_code END,COALESCE(p.requires_identification_act,0),COALESCE((SELECT group_concat(a.name, ', ') FROM identification_act_parts iap JOIN identification_acts a USING(act_id) WHERE iap.part_id=p.part_id),'') FROM order_items oi LEFT JOIN parts p ON p.part_id=oi.part_id WHERE oi.order_id=?1 ORDER BY oi.line_number")?;
    let items = items_stmt
        .query_map([order_id], |r| {
            Ok(OrderItemDto {
                order_item_id: r.get(0)?,
                line_number: r.get(1)?,
                part_id: r.get(2)?,
                product_name: r.get(3)?,
                russian_name: r.get(4)?,
                article: r.get(5)?,
                quantity: r.get(6)?,
                unit_price_usd: r.get(7)?,
                total_price_usd: r.get(8)?,
                unit_weight_kg: r.get(9)?,
                total_weight_kg: r.get(10)?,
                tnved_code: r.get(11)?,
                oktru_code: r.get(12)?,
                requires_identification_act: r.get::<_, i64>(13)? != 0,
                identification_act_names: r.get(14)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut tasks_stmt = conn.prepare("SELECT task_id,title,is_completed,completed_at FROM order_tasks WHERE order_id=?1 ORDER BY task_id")?;
    let tasks = tasks_stmt
        .query_map([order_id], |r| {
            Ok(OrderTaskDto {
                task_id: r.get(0)?,
                title: r.get(1)?,
                is_completed: r.get::<_, i64>(2)? != 0,
                completed_at: r.get(3)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut docs_stmt = conn.prepare("SELECT document_id,order_id,document_type,file_name,added_at FROM documents WHERE order_id=?1 ORDER BY document_id")?;
    let documents = docs_stmt
        .query_map([order_id], |r| {
            Ok(DocumentDto {
                document_id: r.get(0)?,
                order_id: r.get(1)?,
                document_type: r.get(2)?,
                file_name: r.get(3)?,
                added_at: r.get(4)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(OrderDto {
        order_id: head.0,
        order_number: head.1,
        name: head.2,
        order_date: head.3,
        added_at: head.4,
        client_id: head.5,
        contract_number: head.6,
        contract_date: head.7,
        delivery_city: head.8,
        packing: head.9,
        supplier_name: head.10,
        total_price_usd: head.11,
        folder_path: head.12,
        items,
        tasks,
        documents,
    })
}

#[tauri::command]
pub async fn app_get_status(state: State<'_, AppState>) -> Result<Value> {
    let path = state.db_path.clone();
    blocking(move || {
        let conn = open_db(&path)?;
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let translation_configured = credential_entry("gemini-api-key")?.get_password().is_ok();
        Ok(json!({"ready":true,"schemaVersion":version,"translationConfigured":translation_configured}))
    })
    .await
}

#[tauri::command]
pub async fn app_import_legacy_database(
    file_path: String,
    state: State<'_, AppState>,
) -> Result<Value> {
    let source = PathBuf::from(file_path);
    let target = state.db_path.clone();
    let backups = state.data_dir.join("backups");
    blocking(move||{
        let stats=crate::db_migrations::import_legacy_database(&source,&target,&backups)?;
        Ok(json!({"orders":stats.orders,"parts":stats.parts,"clients":stats.clients,"clientsImportedFromLegacyFile":stats.legacy_clients_added}))
    }).await
}

#[tauri::command]
pub async fn clients_list(state: State<'_, AppState>) -> Result<Vec<ClientDto>> {
    let path = state.db_path.clone();
    blocking(move || { let conn=open_db(&path)?; let mut stmt=conn.prepare("SELECT client_id,client_key,name_ru,name_en,address_ru,address_en,bin_ru,bin_en,bank_ru,bank_en FROM clients ORDER BY client_id")?; Ok(stmt.query_map([],|r|Ok(ClientDto{client_id:r.get(0)?,client_key:r.get(1)?,name_ru:r.get(2)?,name_en:r.get(3)?,address_ru:r.get(4)?,address_en:r.get(5)?,bin_ru:r.get(6)?,bin_en:r.get(7)?,bank_ru:r.get(8)?,bank_en:r.get(9)?}))?.collect::<std::result::Result<_,_>>()?) }).await
}

#[tauri::command]
pub async fn orders_list(state: State<'_, AppState>) -> Result<Vec<OrderSummaryDto>> {
    let path = state.db_path.clone();
    blocking(move || { let conn=open_db(&path)?; let mut stmt=conn.prepare("SELECT o.order_id,o.order_number,o.name,o.added_at,o.total_price_usd,s.name FROM orders o JOIN suppliers s USING(supplier_id) ORDER BY o.added_at DESC,o.order_id DESC")?; Ok(stmt.query_map([],|r|Ok(OrderSummaryDto{order_id:r.get(0)?,order_number:r.get(1)?,name:r.get(2)?,added_at:r.get(3)?,total_price_usd:r.get(4)?,supplier_name:r.get(5)?}))?.collect::<std::result::Result<_,_>>()?) }).await
}

#[tauri::command]
pub async fn order_get(order_id: i64, state: State<'_, AppState>) -> Result<OrderDto> {
    let path = state.db_path.clone();
    blocking(move || order_by_id(&open_db(&path)?, order_id)).await
}

#[tauri::command]
pub async fn catalog_search(
    query: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<PartDto>> {
    let path = state.db_path.clone();
    let q = query.unwrap_or_default();
    blocking(move || find_parts(&open_db(&path)?, &q)).await
}

#[tauri::command]
pub async fn catalog_update_part(
    part_id: i64,
    update: Value,
    state: State<'_, AppState>,
) -> Result<PartDto> {
    let path = state.db_path.clone();
    blocking(move||{let conn=open_db(&path)?;let payload=json!({"article":update.get("article"),"original_name":update.get("originalName"),"russian_name":update.get("russianName"),"unit_weight_kg":update.get("unitWeightKg"),"tnved_code":update.get("tnvedCode"),"oktru_code":update.get("oktruCode"),"is_unconfirmed":update.get("isUnconfirmed")});crate::services::update_part(&conn,part_id,&payload)?;find_parts(&conn,"")?.into_iter().find(|p|p.part_id==part_id).ok_or_else(||AppError::not_found("Деталь не найдена"))}).await
}

#[tauri::command]
pub async fn catalog_set_act_requirement(
    part_id: i64,
    required: bool,
    state: State<'_, AppState>,
) -> Result<PartDto> {
    let path = state.db_path.clone();
    blocking(move || {
        let conn = open_db(&path)?;
        let changed = conn.execute(
            "UPDATE parts SET requires_identification_act=?1 WHERE part_id=?2",
            params![i64::from(required), part_id],
        )?;
        if changed == 0 {
            return Err(AppError::not_found("Деталь не найдена"));
        }
        find_parts(&conn, "")?
            .into_iter()
            .find(|p| p.part_id == part_id)
            .ok_or_else(|| AppError::not_found("Деталь не найдена"))
    })
    .await
}

#[tauri::command]
pub async fn order_update(
    order_id: i64,
    update: Value,
    state: State<'_, AppState>,
) -> Result<OrderDto> {
    let path = state.db_path.clone();
    blocking(move||{let conn=open_db(&path)?;let mapped=json!({"name":update.get("name"),"order_date":update.get("orderDate"),"client_id":update.get("clientId"),"contract_number":update.get("contractNumber"),"contract_date":update.get("contractDate"),"delivery_city":update.get("deliveryCity"),"packing":update.get("packing"),"items":update.get("items").and_then(Value::as_array).map(|a|a.iter().map(|i|json!({"order_item_id":i.get("orderItemId"),"product_name":i.get("productName"),"russian_name":i.get("russianName"),"quantity":i.get("quantity"),"unit_price_usd":i.get("unitPriceUsd"),"unit_weight_kg":i.get("unitWeightKg"),"tnved_code":i.get("tnvedCode"),"oktru_code":i.get("oktruCode")})).collect::<Vec<_>>()),"tasks":update.get("tasks").and_then(Value::as_array).map(|a|a.iter().map(|t|json!({"title":t.get("title"),"is_completed":t.get("isCompleted")})).collect::<Vec<_>>())});let tx=conn.unchecked_transaction()?;crate::services::update_order(&tx,order_id,&mapped,&chrono::Utc::now().to_rfc3339())?;tx.commit()?;order_by_id(&conn,order_id)}).await
}

#[tauri::command]
pub async fn order_delete(order_id: i64, state: State<'_, AppState>) -> Result<()> {
    let path = state.db_path.clone();
    let data_dir = state.data_dir.clone();
    blocking(move || {
        let conn = open_db(&path)?;
        let folder: Option<String> = conn
            .query_row(
                "SELECT folder_path FROM orders WHERE order_id=?1",
                [order_id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| AppError::not_found("Заказ не найден"))?;
        conn.execute("DELETE FROM orders WHERE order_id=?1", [order_id])?;
        if let Some(folder) = folder {
            let folder = std::path::PathBuf::from(folder);
            let root = data_dir.join("orders");
            if folder.starts_with(&root) && folder != root && folder.exists() {
                std::fs::remove_dir_all(folder)
                    .map_err(|_| AppError::new(ErrorCode::Io, "Не удалось удалить папку заказа"))?;
            }
        }
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn order_item_delete(
    order_id: i64,
    order_item_id: i64,
    state: State<'_, AppState>,
) -> Result<Value> {
    let path = state.db_path.clone();
    blocking(move||{let mut conn=open_db(&path)?;let tx=conn.transaction()?;let changed=tx.execute("DELETE FROM order_items WHERE order_item_id=?1 AND order_id=?2",params![order_item_id,order_id])?;if changed==0{return Err(AppError::not_found("Позиция заказа не найдена"));}tx.execute("UPDATE orders SET total_price_usd=COALESCE((SELECT SUM(total_price_usd) FROM order_items WHERE order_id=?1),0) WHERE order_id=?1",[order_id])?;let total:f64=tx.query_row("SELECT total_price_usd FROM orders WHERE order_id=?1",[order_id],|r|r.get(0))?;tx.commit()?;Ok(json!({"totalPriceUsd":total}))}).await
}

#[tauri::command]
pub async fn order_set_identification_targets(
    order_id: i64,
    order_item_ids: Vec<i64>,
    state: State<'_, AppState>,
) -> Result<Value> {
    let path = state.db_path.clone();
    blocking(move||{let mut conn=open_db(&path)?;let tx=conn.transaction()?;let exists:i64=tx.query_row("SELECT count(*) FROM orders WHERE order_id=?1",[order_id],|r|r.get(0))?;if exists==0{return Err(AppError::not_found("Заказ не найден"));}tx.execute("UPDATE parts SET requires_identification_act=0 WHERE part_id IN (SELECT part_id FROM order_items WHERE order_id=?1)",[order_id])?;let mut flagged=Vec::new();for item_id in &order_item_ids{let part:Option<i64>=tx.query_row("SELECT part_id FROM order_items WHERE order_id=?1 AND order_item_id=?2",params![order_id,item_id],|r|r.get(0)).optional()?.flatten();if let Some(part_id)=part{tx.execute("UPDATE parts SET requires_identification_act=1 WHERE part_id=?1",[part_id])?;flagged.push(part_id);}}tx.commit()?;Ok(json!({"selected":flagged.len(),"flaggedPartIds":flagged}))}).await
}

#[tauri::command]
pub async fn acts_list(state: State<'_, AppState>) -> Result<Vec<ActSummaryDto>> {
    let path = state.db_path.clone();
    blocking(move||{let conn=open_db(&path)?;let mut stmt=conn.prepare("SELECT a.act_id,a.name,a.created_at,count(p.part_id) FROM identification_acts a LEFT JOIN identification_act_parts p USING(act_id) GROUP BY a.act_id ORDER BY a.created_at DESC,a.act_id DESC")?;Ok(stmt.query_map([],|r|Ok(ActSummaryDto{act_id:r.get(0)?,name:r.get(1)?,created_at:r.get(2)?,part_count:r.get(3)?}))?.collect::<std::result::Result<_,_>>()?) }).await
}

#[tauri::command]
pub async fn act_get(act_id: i64, state: State<'_, AppState>) -> Result<ActDto> {
    let path = state.db_path.clone();
    blocking(move || {
        let conn = open_db(&path)?;
        let (name, created_at): (String, String) = conn
            .query_row(
                "SELECT name,created_at FROM identification_acts WHERE act_id=?1",
                [act_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| AppError::not_found("Акт не найден"))?;
        let parts = find_parts(&conn, "")?
            .into_iter()
            .filter(|p| {
                conn.query_row(
                    "SELECT 1 FROM identification_act_parts WHERE act_id=?1 AND part_id=?2",
                    params![act_id, p.part_id],
                    |_| Ok(()),
                )
                .optional()
                .ok()
                .flatten()
                .is_some()
            })
            .collect::<Vec<_>>();
        Ok(ActDto {
            act_id,
            name,
            created_at,
            part_count: parts.len() as i64,
            parts,
        })
    })
    .await
}

#[tauri::command]
pub async fn act_create(name: String, state: State<'_, AppState>) -> Result<ActSummaryDto> {
    let path = state.db_path.clone();
    blocking(move || {
        let name = name.trim().to_owned();
        if name.is_empty() {
            return Err(AppError::validation("Укажите название акта"));
        }
        let conn = open_db(&path)?;
        conn.execute("INSERT INTO identification_acts(name) VALUES(?1)", [&name])?;
        let id = conn.last_insert_rowid();
        Ok(ActSummaryDto {
            act_id: id,
            name,
            created_at: conn.query_row(
                "SELECT created_at FROM identification_acts WHERE act_id=?1",
                [id],
                |r| r.get(0),
            )?,
            part_count: 0,
        })
    })
    .await
}

#[tauri::command]
pub async fn act_delete(act_id: i64, state: State<'_, AppState>) -> Result<()> {
    let path = state.db_path.clone();
    blocking(move || {
        let conn = open_db(&path)?;
        if conn.execute("DELETE FROM identification_acts WHERE act_id=?1", [act_id])? == 0 {
            return Err(AppError::not_found("Акт не найден"));
        }
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn act_add_part(act_id: i64, part_id: i64, state: State<'_, AppState>) -> Result<()> {
    let path = state.db_path.clone();
    blocking(move||{let conn=open_db(&path)?;conn.execute("INSERT INTO identification_act_parts(act_id,part_id) VALUES(?1,?2)",params![act_id,part_id]).map_err(|e|if matches!(e,rusqlite::Error::SqliteFailure(ref x,_) if x.code==rusqlite::ErrorCode::ConstraintViolation){AppError::new(ErrorCode::Conflict,"Деталь уже добавлена в акт или не существует")}else{AppError::database()})?;Ok(())}).await
}

#[tauri::command]
pub async fn act_remove_part(act_id: i64, part_id: i64, state: State<'_, AppState>) -> Result<()> {
    let path = state.db_path.clone();
    blocking(move || {
        let conn = open_db(&path)?;
        conn.execute(
            "DELETE FROM identification_act_parts WHERE act_id=?1 AND part_id=?2",
            params![act_id, part_id],
        )?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn catalog_create_update_template(
    mode: String,
    state: State<'_, AppState>,
) -> Result<Value> {
    let path = state.db_path.clone();
    let output_dir = state.data_dir.join("BaseUpdate");
    blocking(move || {
        if mode != "new" && mode != "missing" {
            return Err(AppError::validation("Режим шаблона указан некорректно"));
        }
        std::fs::create_dir_all(&output_dir)
            .map_err(|_| AppError::new(ErrorCode::Io, "Не удалось создать папку шаблонов"))?;
        let conn = open_db(&path)?;
        let sql = if mode == "missing" {
            "SELECT article,original_name,russian_name,unit_weight_kg,tnved_code,oktru_code FROM parts WHERE COALESCE(is_unconfirmed,0)=1 ORDER BY article"
        } else {
            "SELECT article,original_name,russian_name,unit_weight_kg,tnved_code,oktru_code FROM parts ORDER BY article"
        };
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt.query_map([], |r| {
            Ok(crate::xlsx_import::BaseUpdateRow {
                article: r.get(0)?,
                original_name: r.get(1)?,
                russian_name: r.get(2)?,
                unit_weight_kg: r.get(3)?,
                tnved_code: r.get(4)?,
                oktru_code: r.get(5)?,
            })
        })?.collect::<std::result::Result<Vec<_>, _>>()?;
        let file_name = format!("{}_{}.xlsx", if mode == "new" { "BaseUpdate" } else { "BaseMissing" }, chrono::Local::now().format("%Y%m%d_%H%M%S"));
        let output = output_dir.join(&file_name);
        crate::documents_xlsx::create_base_update_workbook(&rows, &output)?;
        Ok(json!({ "fileName": file_name }))
    }).await
}

#[tauri::command]
pub async fn catalog_import_update(
    file_path: String,
    state: State<'_, AppState>,
) -> Result<ImportSummaryDto> {
    let db_path = state.db_path.clone();
    let input = PathBuf::from(file_path);
    blocking(move || {
        let bytes = std::fs::read(&input).map_err(|_| AppError::new(ErrorCode::Io, "Не удалось прочитать XLSX"))?;
        crate::files::validate_upload_content(input.file_name().and_then(|n|n.to_str()).unwrap_or(""), &bytes, &[".xlsx"])?;
        let rows = crate::xlsx_import::import_base_update_xlsx(&input)?;
        let mut conn = open_db(&db_path)?;
        let tx = conn.transaction()?;
        let supplier_id: i64 = tx.query_row("SELECT supplier_id FROM suppliers WHERE is_active=1 ORDER BY sort_order,supplier_id LIMIT 1", [], |r| r.get(0)).optional()?.ok_or_else(AppError::database)?;
        let mut summary = ImportSummaryDto::default();
        for item in rows {
            let existing: Option<i64> = tx.query_row("SELECT part_id FROM parts WHERE upper(trim(article))=upper(trim(?1))", [&item.article], |r|r.get(0)).optional()?;
            match existing {
                Some(id) => {
                    tx.execute("UPDATE parts SET original_name=COALESCE(NULLIF(?1,''),original_name),russian_name=COALESCE(NULLIF(?2,''),russian_name),unit_weight_kg=COALESCE(?3,unit_weight_kg),tnved_code=COALESCE(NULLIF(tnved_code,''),NULLIF(?4,'')),oktru_code=COALESCE(NULLIF(?5,''),oktru_code),is_unconfirmed=0 WHERE part_id=?6", params![item.original_name,item.russian_name,item.unit_weight_kg,item.tnved_code,item.oktru_code,id])?;
                    summary.updated += 1;
                }
                None => {
                    let Some(original) = item.original_name.as_deref().filter(|s|!s.trim().is_empty()) else { summary.skipped += 1; continue; };
                    tx.execute("INSERT INTO parts(supplier_id,article,original_name,russian_name,unit_weight_kg,tnved_code,oktru_code,is_unconfirmed) VALUES(?1,?2,?3,NULLIF(?4,''),?5,NULLIF(?6,''),NULLIF(?7,''),0)",params![supplier_id,item.article,original,item.russian_name,item.unit_weight_kg,item.tnved_code,item.oktru_code])?;
                    summary.inserted += 1;
                }
            }
        }
        tx.commit()?;
        Ok(summary)
    }).await
}

fn read_tnved_import_file(input: &PathBuf) -> Result<Vec<crate::xlsx_import::TnvedImportRow>> {
    let bytes = std::fs::read(input)
        .map_err(|_| AppError::new(ErrorCode::Io, "Не удалось прочитать XLSX"))?;
    crate::files::validate_upload_content(
        input.file_name().and_then(|name| name.to_str()).unwrap_or(""),
        &bytes,
        &[".xlsx"],
    )?;
    crate::xlsx_import::import_tnved_xlsx(input)
}

#[tauri::command]
pub async fn catalog_preview_tnved_import(
    file_path: String,
    state: State<'_, AppState>,
) -> Result<TnvedImportPreviewDto> {
    let path = state.db_path.clone();
    let input = PathBuf::from(file_path);
    blocking(move || {
        let rows = read_tnved_import_file(&input)?;
        let conn = open_db(&path)?;
        let mut preview = TnvedImportPreviewDto {
            rows: Vec::with_capacity(rows.len()),
            new_codes: 0,
            conflicts: 0,
            unchanged: 0,
            unmatched: 0,
        };
        for row in rows {
            let existing: Option<(i64, Option<String>)> = conn
                .query_row(
                    "SELECT part_id,tnved_code FROM parts WHERE upper(trim(article))=upper(trim(?1)) ORDER BY part_id LIMIT 1",
                    [&row.article],
                    |record| Ok((record.get(0)?, record.get(1)?)),
                )
                .optional()?;
            let (current_code, status) = match existing {
                None => {
                    preview.unmatched += 1;
                    (None, "unmatched")
                }
                Some((_, current)) if current.as_deref().unwrap_or("").trim().is_empty() => {
                    preview.new_codes += 1;
                    (None, "new")
                }
                Some((_, current)) if current.as_deref().map(str::trim) == Some(row.tnved_code.as_str()) => {
                    preview.unchanged += 1;
                    (current, "unchanged")
                }
                Some((_, current)) => {
                    preview.conflicts += 1;
                    (current, "conflict")
                }
            };
            preview.rows.push(TnvedImportPreviewRowDto {
                article: row.article,
                current_code,
                imported_code: row.tnved_code,
                status: status.to_owned(),
            });
        }
        Ok(preview)
    })
    .await
}

#[tauri::command]
pub async fn catalog_apply_tnved_import(
    file_path: String,
    replace_existing: bool,
    state: State<'_, AppState>,
) -> Result<TnvedImportResultDto> {
    let path = state.db_path.clone();
    let input = PathBuf::from(file_path);
    blocking(move || {
        let rows = read_tnved_import_file(&input)?;
        let mut conn = open_db(&path)?;
        let tx = conn.transaction()?;
        let mut result = TnvedImportResultDto {
            updated: 0,
            replaced: 0,
            unchanged: 0,
            unmatched: 0,
        };
        for row in rows {
            let existing: Option<(i64, Option<String>)> = tx
                .query_row(
                    "SELECT part_id,tnved_code FROM parts WHERE upper(trim(article))=upper(trim(?1)) ORDER BY part_id LIMIT 1",
                    [&row.article],
                    |record| Ok((record.get(0)?, record.get(1)?)),
                )
                .optional()?;
            match existing {
                None => result.unmatched += 1,
                Some((part_id, current)) if current.as_deref().unwrap_or("").trim().is_empty() => {
                    tx.execute(
                        "UPDATE parts SET tnved_code=?1 WHERE part_id=?2",
                        params![row.tnved_code, part_id],
                    )?;
                    result.updated += 1;
                }
                Some((_, current)) if current.as_deref().map(str::trim) == Some(row.tnved_code.as_str()) => {
                    result.unchanged += 1;
                }
                Some((part_id, _)) if replace_existing => {
                    tx.execute(
                        "UPDATE parts SET tnved_code=?1 WHERE part_id=?2",
                        params![row.tnved_code, part_id],
                    )?;
                    result.replaced += 1;
                }
                Some((_, _)) => result.unchanged += 1,
            }
        }
        tx.commit()?;
        Ok(result)
    })
    .await
}

#[tauri::command]
pub async fn order_import_identification_targets(
    order_id: i64,
    file_path: String,
    state: State<'_, AppState>,
) -> Result<ImportSummaryDto> {
    let path = state.db_path.clone();
    let input = PathBuf::from(file_path);
    blocking(move || {
        let bytes = std::fs::read(&input)
            .map_err(|_| AppError::new(ErrorCode::Io, "Не удалось прочитать XLSX"))?;
        crate::files::validate_upload_content(
            input.file_name().and_then(|n| n.to_str()).unwrap_or(""),
            &bytes,
            &[".xlsx"],
        )?;
        let rows = crate::xlsx_import::import_identification_xlsx(&input)?;
        let mut conn = open_db(&path)?;
        let tx = conn.transaction()?;
        let mut summary = ImportSummaryDto::default();
        for row in rows {
            let part: Option<i64> = tx
                .query_row(
                    "SELECT part_id FROM parts WHERE upper(trim(article))=upper(trim(?1))",
                    [&row.article],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(id) = part {
                tx.execute(
                    "UPDATE parts SET requires_identification_act=1 WHERE part_id=?1",
                    [id],
                )?;
                summary.attached += 1;
            } else {
                summary.skipped += 1;
            }
        }
        if tx.query_row::<i64, _, _>(
            "SELECT count(*) FROM orders WHERE order_id=?1",
            [order_id],
            |r| r.get(0),
        )? == 0
        {
            return Err(AppError::not_found("Заказ не найден"));
        }
        tx.commit()?;
        Ok(summary)
    })
    .await
}

#[tauri::command]
pub async fn act_import_xlsx(
    act_id: i64,
    file_path: String,
    state: State<'_, AppState>,
) -> Result<ImportSummaryDto> {
    let path = state.db_path.clone();
    let input = PathBuf::from(file_path);
    blocking(move || {
        let bytes = std::fs::read(&input)
            .map_err(|_| AppError::new(ErrorCode::Io, "Не удалось прочитать XLSX"))?;
        crate::files::validate_upload_content(
            input.file_name().and_then(|n| n.to_str()).unwrap_or(""),
            &bytes,
            &[".xlsx"],
        )?;
        let rows = crate::xlsx_import::import_identification_xlsx(&input)?;
        let mut conn = open_db(&path)?;
        let tx = conn.transaction()?;
        let mut summary = ImportSummaryDto::default();
        if tx.query_row::<i64, _, _>(
            "SELECT count(*) FROM identification_acts WHERE act_id=?1",
            [act_id],
            |r| r.get(0),
        )? == 0
        {
            return Err(AppError::not_found("Акт не найден"));
        }
        for row in rows {
            let part: Option<i64> = tx
                .query_row(
                    "SELECT part_id FROM parts WHERE upper(trim(article))=upper(trim(?1))",
                    [&row.article],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(id) = part {
                if tx.execute(
                    "INSERT OR IGNORE INTO identification_act_parts(act_id,part_id) VALUES(?1,?2)",
                    params![act_id, id],
                )? == 1
                {
                    summary.attached += 1
                } else {
                    summary.skipped += 1;
                }
            } else {
                summary.skipped += 1;
            }
        }
        tx.commit()?;
        Ok(summary)
    })
    .await
}

#[tauri::command]
pub async fn order_document_add(
    order_id: i64,
    document_type: String,
    file_path: String,
    state: State<'_, AppState>,
) -> Result<()> {
    let path = state.db_path.clone();
    let data_dir = state.data_dir.clone();
    let input = PathBuf::from(file_path);
    blocking(move||{if !["contract_original","contract_signed","invoice","packing","gtd","permit","other"].contains(&document_type.as_str()){return Err(AppError::validation("Тип документа указан некорректно"));}let bytes=std::fs::read(&input).map_err(|_|AppError::new(ErrorCode::Io,"Не удалось прочитать файл"))?;crate::files::validate_document_upload(input.file_name().and_then(|n|n.to_str()).unwrap_or(""),&bytes)?;let mut conn=open_db(&path)?;let tx=conn.transaction()?;if tx.query_row::<i64,_,_>("SELECT count(*) FROM orders WHERE order_id=?1",[order_id],|r|r.get(0))?==0{return Err(AppError::not_found("Заказ не найден"));}let folder=data_dir.join("orders").join(order_id.to_string());std::fs::create_dir_all(&folder).map_err(|_|AppError::new(ErrorCode::Io,"Не удалось создать папку заказа"))?;let file_name=crate::formatting::safe_filename(input.file_name().and_then(|n|n.to_str()).unwrap_or("document"));let dest=folder.join(&file_name);std::fs::copy(&input,&dest).map_err(|_|AppError::new(ErrorCode::Io,"Не удалось скопировать документ"))?;tx.execute("UPDATE orders SET folder_path=?1 WHERE order_id=?2",params![folder.to_string_lossy(),order_id])?;tx.execute("INSERT OR IGNORE INTO documents(order_id,document_type,file_name,file_path) VALUES(?1,?2,?3,?4)",params![order_id,document_type,file_name,dest.to_string_lossy()])?;tx.commit()?;Ok(())}).await
}

#[tauri::command]
pub async fn order_generate_documents(order_id: i64, state: State<'_, AppState>) -> Result<Value> {
    let path = state.db_path.clone();
    let data_dir = state.data_dir.clone();
    let resources = state.resource_dir.clone();
    blocking(move||{let conn=open_db(&path)?;let order=order_by_id(&conn,order_id)?;let client_id=order.client_id.ok_or_else(||AppError::validation("Для заказа не выбран клиент"))?;let client=conn.query_row("SELECT client_id,client_key,name_ru,name_en,address_ru,address_en,bin_ru,bin_en,bank_ru,bank_en FROM clients WHERE client_id=?1",[client_id],|r|Ok(ClientDto{client_id:r.get(0)?,client_key:r.get(1)?,name_ru:r.get(2)?,name_en:r.get(3)?,address_ru:r.get(4)?,address_en:r.get(5)?,bin_ru:r.get(6)?,bin_en:r.get(7)?,bank_ru:r.get(8)?,bank_en:r.get(9)?})).optional()?.ok_or_else(||AppError::not_found("Клиент не найден"))?;let o=crate::document_models::OrderDocumentData{contract_number:order.contract_number.clone(),contract_date:order.contract_date.clone(),delivery_city:order.delivery_city.clone(),packing:order.packing.clone()};let c=crate::document_models::ClientDocumentData{name_ru:client.name_ru,name_en:client.name_en,address_ru:client.address_ru,address_en:client.address_en,bin_ru:client.bin_ru,bin_en:client.bin_en,bank_ru:client.bank_ru,bank_en:client.bank_en};let items=order.items.iter().map(|x|crate::document_models::DocumentItem{product_name:x.product_name.clone(),russian_name:x.russian_name.clone(),article:x.article.clone(),tnved_code:x.tnved_code.clone(),quantity:x.quantity,unit_price_usd:x.unit_price_usd,total_price_usd:x.total_price_usd,unit_weight_kg:x.unit_weight_kg}).collect::<Vec<_>>();let folder=data_dir.join("orders").join(order_id.to_string());std::fs::create_dir_all(&folder).map_err(|_|AppError::new(ErrorCode::Io,"Не удалось создать папку заказа"))?;let template_dir=resources.join("resources").join("DockGeneratorModule");let template_dir=if template_dir.exists(){template_dir}else{PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources").join("DockGeneratorModule")};let stamp=chrono::Local::now().format("%Y%m%d_%H%M%S");let contract=folder.join(format!("Contract_{stamp}.docx"));let invoice=folder.join(format!("Invoice_{stamp}.xlsx"));let packing=folder.join(format!("Packing_{stamp}.xlsx"));crate::documents_docx::generate_contract(&template_dir.join("contract_template.docx"),&o,&items,&c,&contract)?;crate::documents_xlsx::generate_invoice(&template_dir.join("invoice_template.xlsx"),&o,&items,&c,&invoice)?;crate::documents_xlsx::generate_packing_list(&template_dir.join("packing_list_template.xlsx"),&o,&items,&c,&packing)?;let files=[contract,invoice,packing];let mut db=open_db(&path)?;let tx=db.transaction()?;tx.execute("UPDATE orders SET folder_path=?1 WHERE order_id=?2",params![folder.to_string_lossy(),order_id])?;for (file,kind) in files.iter().zip(["contract_original","invoice","packing"]){tx.execute("INSERT INTO documents(order_id,document_type,file_name,file_path) VALUES(?1,?2,?3,?4)",params![order_id,kind,file.file_name().and_then(|n|n.to_str()).unwrap_or(""),file.to_string_lossy()])?;}tx.commit()?;Ok(json!({"files":files.iter().filter_map(|p|p.file_name().and_then(|n|n.to_str())).collect::<Vec<_>>(),"warnings":[]}))}).await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn order_import_pdf(
    file_path: String,
    name: String,
    order_number: String,
    client_id: i64,
    contract_number: String,
    contract_date: String,
    delivery_city: String,
    packing: String,
    state: State<'_, AppState>,
) -> Result<Value> {
    let db_path = state.db_path.clone();
    let data_dir = state.data_dir.clone();
    let resource_dir = state.resource_dir.clone();
    let pdfium_candidates = [
        resource_dir.join("pdfium.dll"),
        resource_dir.join("pdfium/pdfium.dll"),
        resource_dir.join("resources/pdfium/pdfium.dll"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/pdfium/pdfium.dll"),
    ];
    let pdfium = pdfium_candidates
        .into_iter()
        .find(|path| path.is_file())
        .unwrap_or_else(|| resource_dir.join("pdfium.dll"));
    let input = PathBuf::from(file_path);
    blocking(move || {
        let name = name.trim().to_owned();
        let order_number = order_number.trim().to_owned();
        if name.is_empty() || order_number.is_empty() {
            return Err(AppError::validation("Название и номер заказа обязательны"));
        }
        let content = std::fs::read(&input).map_err(|_| AppError::new(ErrorCode::Io, "Не удалось прочитать PDF"))?;
        crate::files::validate_upload_content(input.file_name().and_then(|v| v.to_str()).unwrap_or(""), &content, &[".pdf"])?;
        if !pdfium.exists() {
            return Err(AppError::new(ErrorCode::ImportParse, "Компонент PDFium не найден в комплекте приложения"));
        }
        let rows = crate::pdf_import::parse_pdf(&input, &pdfium)?;
        let mut conn = open_db(&db_path)?;
        let supplier_id:i64 = conn.query_row("SELECT supplier_id FROM suppliers WHERE is_active=1 ORDER BY sort_order,supplier_id LIMIT 1",[],|r|r.get(0)).optional()?.ok_or_else(AppError::database)?;
        let tx=conn.transaction()?;
        let mut parts=std::collections::HashMap::new();
        {
            let mut stmt=tx.prepare("SELECT part_id,article,original_name,russian_name,unit_weight_kg,tnved_code,oktru_code FROM parts ORDER BY part_id")?;
            for row in stmt.query_map([],|r|Ok((r.get::<_,String>(1)?,crate::pdf_import::PartLookup{part_id:r.get(0)?,original_name:r.get(2)?,russian_name:r.get(3)?,unit_weight_kg:r.get(4)?,tnved_code:r.get(5)?,oktru_code:r.get(6)?})))? {
                let (article,part)=row?; parts.entry(article.trim().to_uppercase()).or_insert(part);
            }
        }
        for row in &rows {
            let key=row.article.trim().to_uppercase();
            if parts.contains_key(&key) { continue; }
            let original_name=row.description.trim();
            if original_name.is_empty() {
                return Err(AppError::validation(format!("Для артикула {} не найдено английское описание",row.article)));
            }
            tx.execute("INSERT INTO parts(supplier_id,article,original_name,is_unconfirmed) VALUES(?1,?2,?3,1)",params![supplier_id,row.article,original_name])?;
            let part_id=tx.last_insert_rowid();
            parts.insert(key,crate::pdf_import::PartLookup{part_id,original_name:original_name.to_owned(),russian_name:None,unit_weight_kg:None,tnved_code:None,oktru_code:None});
        }
        let enriched=crate::pdf_import::enrich_rows(&rows,&parts);
        tx.execute("INSERT INTO orders(supplier_id,order_number,name,client_id,contract_number,contract_date,delivery_city,packing) VALUES(?1,?2,?3,?4,?5,NULLIF(?6,''),?7,?8)",params![supplier_id,order_number,name,client_id,contract_number,contract_date,if delivery_city.trim().is_empty(){"Уральск"}else{&delivery_city},if packing.trim().is_empty(){"Коробка"}else{&packing}]).map_err(|e|if matches!(e,rusqlite::Error::SqliteFailure(ref x,_) if x.code==rusqlite::ErrorCode::ConstraintViolation){AppError::new(ErrorCode::Conflict,"Номер заказа уже используется")}else{AppError::database()})?;
        let order_id=tx.last_insert_rowid();
        let folder=data_dir.join("orders").join(order_id.to_string());
        std::fs::create_dir_all(&folder).map_err(|_|AppError::new(ErrorCode::Io,"Не удалось создать папку заказа"))?;
        let source_name=crate::formatting::safe_filename(input.file_name().and_then(|v|v.to_str()).unwrap_or("source.pdf"));
        std::fs::copy(&input,folder.join(source_name)).map_err(|_|AppError::new(ErrorCode::Io,"Не удалось сохранить исходный PDF"))?;
        tx.execute("UPDATE orders SET folder_path=?1 WHERE order_id=?2",params![folder.to_string_lossy(),order_id])?;
        for (index,item) in enriched.iter().enumerate(){tx.execute("INSERT INTO order_items(order_id,line_number,part_id,product_name,russian_name,article,quantity,unit_price_usd,total_price_usd,unit_weight_kg,total_weight_kg,tnved_code,oktru_code) VALUES(?1,?2,?3,?4,NULLIF(?5,''),?6,?7,?8,?9,?10,?11,NULLIF(?12,''),NULLIF(?13,''))",params![order_id,index as i64+1,item.part_id,item.description,item.russian_name,item.article,item.quantity,item.unit_price_usd,item.total_price_usd,item.unit_weight_kg.as_f64(),item.total_weight_kg,item.tnved_code,item.oktru_code])?;}
        tx.execute("UPDATE orders SET total_price_usd=COALESCE((SELECT SUM(total_price_usd) FROM order_items WHERE order_id=?1),0) WHERE order_id=?1",[order_id])?;
        tx.commit()?;
        let order=order_by_id(&conn,order_id)?;
        Ok(json!({"order":order,"summary":{"inserted":order.items.len(),"updated":0,"attached":0,"skipped":0}}))
    }).await
}

struct GeminiProvider {
    key: String,
    dictionary: &'static str,
}

impl crate::translation::TranslationProvider for GeminiProvider {
    fn translate(
        &mut self,
        original_name: &str,
        timeout: std::time::Duration,
    ) -> std::result::Result<String, crate::translation::TranslationProviderError> {
        let client = reqwest::blocking::Client::builder()
            .timeout(timeout)
            .build()
            .map_err(|_| crate::translation::TranslationProviderError)?;
        let url = format!(
            "https://generativelanguage.googleapis.com/v1beta/models/gemini-3.1-flash-lite:generateContent?key={}",
            self.key
        );
        let prompt = crate::translation::build_gemini_prompt(self.dictionary, original_name);
        let response = client
            .post(url)
            .json(&json!({
                "contents": [{"parts": [{"text": prompt}]}],
                "generationConfig": {"temperature": 0.1, "maxOutputTokens": 120}
            }))
            .send()
            .map_err(|_| crate::translation::TranslationProviderError)?;
        if !response.status().is_success() {
            return Err(crate::translation::TranslationProviderError);
        }
        let body: Value = response
            .json()
            .map_err(|_| crate::translation::TranslationProviderError)?;
        body.pointer("/candidates/0/content/parts/0/text")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or(crate::translation::TranslationProviderError)
    }
}

fn credential_entry(account: &str) -> Result<keyring::Entry> {
    keyring::Entry::new("com.abnsolution.desktop", account).map_err(|_| {
        AppError::new(
            ErrorCode::Internal,
            "Не удалось открыть Windows Credential Manager",
        )
    })
}

#[tauri::command]
pub async fn translation_settings_get() -> Result<Value> {
    blocking(move || {
        let configured = credential_entry("gemini-api-key")?.get_password().is_ok();
        Ok(json!({"configured":configured,"model":"gemini-3.1-flash-lite"}))
    })
    .await
}

#[tauri::command]
pub async fn translation_secret_set(secret: String) -> Result<Value> {
    blocking(move || {
        if secret.trim().is_empty() {
            return Err(AppError::validation("Ключ Gemini не может быть пустым"));
        }
        credential_entry("gemini-api-key")?
            .set_password(secret.trim())
            .map_err(|_| {
                AppError::new(
                    ErrorCode::Internal,
                    "Не удалось сохранить ключ Gemini в Windows Credential Manager",
                )
            })?;
        Ok(json!({"configured":true}))
    })
    .await
}

#[tauri::command]
pub async fn translation_secret_clear() -> Result<Value> {
    blocking(move || {
        let entry = credential_entry("gemini-api-key")?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(json!({"configured":false})),
            Err(_) => Err(AppError::new(
                ErrorCode::Internal,
                "Не удалось удалить ключ Gemini из Windows Credential Manager",
            )),
        }
    })
    .await
}

#[tauri::command]
pub async fn order_translate(
    order_id: i64,
    state: State<'_, AppState>,
) -> Result<TranslationResultDto> {
    let path = state.db_path.clone();
    blocking(move || {
        let key = credential_entry("gemini-api-key")?
            .get_password()
            .map_err(|_| {
                AppError::new(
                    ErrorCode::Validation,
                    "Сначала сохраните ключ Gemini в настройках",
                )
            })?;
        let conn = open_db(&path)?;
        let dictionary =
            include_str!("../resources/TranslationModule/Great_Plains_translation_dictionary.md");
        let mut provider = GeminiProvider { key, dictionary };
        let outcome = crate::translation::translate_order_items(&conn, order_id, &mut provider)?;
        let order = order_by_id(&conn, order_id)?;
        Ok(TranslationResultDto {
            translated: outcome.translated,
            failed: outcome.failed,
            timed_out: outcome.timed_out,
            message: outcome.message,
            items: order.items,
        })
    })
    .await
}
