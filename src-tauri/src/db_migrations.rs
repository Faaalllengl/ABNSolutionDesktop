use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags, OptionalExtension, backup::Backup, params};

use crate::{AppError, ErrorCode, Result};

const CURRENT_VERSION: i64 = 2;

fn table_exists(conn: &Connection, table: &str) -> Result<bool> {
    Ok(conn
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1",
            [table],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

fn columns(conn: &Connection, table: &str) -> Result<Vec<String>> {
    let mut stmt = conn.prepare(&format!(
        "PRAGMA table_info(\"{}\")",
        table.replace('"', "")
    ))?;
    Ok(stmt
        .query_map([], |r| r.get(1))?
        .collect::<std::result::Result<_, _>>()?)
}

fn ensure_column(conn: &Connection, table: &str, name: &str, definition: &str) -> Result<()> {
    if !columns(conn, table)?.iter().any(|c| c == name) {
        conn.execute_batch(&format!(
            "ALTER TABLE {table} ADD COLUMN {name} {definition}"
        ))?;
    }
    Ok(())
}

fn rebuild_legacy_order_items(conn: &Connection) -> Result<()> {
    let mut stmt = conn.prepare("PRAGMA table_info(order_items)")?;
    let info = stmt
        .query_map([], |r| {
            Ok((r.get::<_, String>(1)?, r.get::<_, i64>(3)? != 0))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    if !["unit_weight_kg", "total_weight_kg", "tnved_code"]
        .iter()
        .any(|name| {
            info.iter()
                .any(|(column, not_null)| column == name && *not_null)
        })
    {
        return Ok(());
    }
    let old_columns = info
        .iter()
        .map(|(name, _)| name.as_str())
        .collect::<std::collections::HashSet<_>>();
    let expression = |column: &str, fallback: &str| {
        if old_columns.contains(column) {
            column
        } else {
            fallback
        }
        .to_owned()
    };
    let target_columns = [
        "order_item_id",
        "order_id",
        "line_number",
        "part_id",
        "product_name",
        "article",
        "quantity",
        "unit_price_usd",
        "total_price_usd",
        "unit_weight_kg",
        "total_weight_kg",
        "tnved_code",
        "oktru_code",
        "russian_name",
        "identification_target",
    ];
    let fallbacks = [
        "NULL", "NULL", "NULL", "NULL", "''", "''", "0", "0", "0", "NULL", "NULL", "NULL", "NULL",
        "NULL", "0",
    ];
    let sources = target_columns
        .iter()
        .zip(fallbacks)
        .map(|(name, fallback)| expression(name, fallback))
        .collect::<Vec<_>>()
        .join(",");
    conn.execute_batch(
        "DROP TABLE IF EXISTS order_items_migration;
        CREATE TABLE order_items_migration (
          order_item_id INTEGER PRIMARY KEY,
          order_id INTEGER NOT NULL REFERENCES orders(order_id) ON DELETE CASCADE,
          line_number INTEGER NOT NULL,
          part_id INTEGER REFERENCES parts(part_id),
          product_name TEXT NOT NULL,
          article TEXT NOT NULL,
          quantity NUMERIC NOT NULL CHECK(quantity>0),
          unit_price_usd NUMERIC NOT NULL CHECK(unit_price_usd>=0),
          total_price_usd NUMERIC NOT NULL CHECK(total_price_usd>=0),
          unit_weight_kg NUMERIC CHECK(unit_weight_kg IS NULL OR unit_weight_kg>=0),
          total_weight_kg NUMERIC CHECK(total_weight_kg IS NULL OR total_weight_kg>=0),
          tnved_code TEXT,
          oktru_code TEXT,
          russian_name TEXT,
          identification_target INTEGER NOT NULL DEFAULT 0 CHECK(identification_target IN(0,1)),
          UNIQUE(order_id,line_number)
        );",
    )?;
    conn.execute_batch(&format!(
        "INSERT INTO order_items_migration ({}) SELECT {sources} FROM order_items; DROP TABLE order_items; ALTER TABLE order_items_migration RENAME TO order_items;",
        target_columns.join(",")
    ))?;
    Ok(())
}

pub fn migrate_to_current(conn: &Connection) -> Result<()> {
    if !table_exists(conn, "orders")?
        || !table_exists(conn, "order_items")?
        || !table_exists(conn, "parts")?
        || !table_exists(conn, "suppliers")?
    {
        return Err(AppError::new(
            ErrorCode::ImportParse,
            "Файл не содержит базовую схему заказов ABN Solution",
        ));
    }
    conn.execute_batch("PRAGMA foreign_keys=ON;")?;
    rebuild_legacy_order_items(conn)?;
    conn.execute_batch("CREATE TABLE IF NOT EXISTS clients(client_id INTEGER PRIMARY KEY,client_key TEXT NOT NULL UNIQUE,name_ru TEXT NOT NULL,name_en TEXT NOT NULL,address_ru TEXT NOT NULL,address_en TEXT NOT NULL,bin_ru TEXT NOT NULL,bin_en TEXT NOT NULL,bank_ru TEXT NOT NULL,bank_en TEXT NOT NULL,created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);
    CREATE TABLE IF NOT EXISTS identification_acts(act_id INTEGER PRIMARY KEY,name TEXT NOT NULL,created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);
    CREATE TABLE IF NOT EXISTS identification_act_parts(act_id INTEGER NOT NULL REFERENCES identification_acts(act_id) ON DELETE CASCADE,part_id INTEGER NOT NULL REFERENCES parts(part_id),added_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,PRIMARY KEY(act_id,part_id));
    CREATE TABLE IF NOT EXISTS documents(document_id INTEGER PRIMARY KEY,order_id INTEGER NOT NULL REFERENCES orders(order_id) ON DELETE CASCADE,document_type TEXT NOT NULL,file_name TEXT NOT NULL,file_path TEXT NOT NULL,added_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);
    CREATE TABLE IF NOT EXISTS order_tasks(task_id INTEGER PRIMARY KEY,order_id INTEGER NOT NULL REFERENCES orders(order_id) ON DELETE CASCADE,title TEXT NOT NULL,is_completed INTEGER NOT NULL DEFAULT 0 CHECK(is_completed IN(0,1)),created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,completed_at TEXT);")?;

    for (name, definition) in [
        ("client_id", "INTEGER REFERENCES clients(client_id)"),
        ("contract_number", "TEXT"),
        ("contract_date", "TEXT"),
        ("delivery_city", "TEXT NOT NULL DEFAULT 'Уральск'"),
        ("packing", "TEXT NOT NULL DEFAULT 'Коробка'"),
    ] {
        ensure_column(conn, "orders", name, definition)?;
    }
    for (name, definition) in [
        ("part_id", "INTEGER REFERENCES parts(part_id)"),
        (
            "unit_weight_kg",
            "NUMERIC CHECK(unit_weight_kg IS NULL OR unit_weight_kg>=0)",
        ),
        (
            "total_weight_kg",
            "NUMERIC CHECK(total_weight_kg IS NULL OR total_weight_kg>=0)",
        ),
        ("tnved_code", "TEXT"),
        ("oktru_code", "TEXT"),
        ("russian_name", "TEXT"),
        (
            "identification_target",
            "INTEGER NOT NULL DEFAULT 0 CHECK(identification_target IN(0,1))",
        ),
    ] {
        ensure_column(conn, "order_items", name, definition)?;
    }
    ensure_column(
        conn,
        "parts",
        "requires_identification_act",
        "INTEGER NOT NULL DEFAULT 0 CHECK(requires_identification_act IN(0,1))",
    )?;

    conn.execute_batch("CREATE INDEX IF NOT EXISTS idx_identification_act_parts_part ON identification_act_parts(part_id);
    CREATE INDEX IF NOT EXISTS idx_orders_client ON orders(client_id);
    CREATE INDEX IF NOT EXISTS idx_documents_order ON documents(order_id);
    CREATE INDEX IF NOT EXISTS idx_order_items_article ON order_items(article);")?;
    conn.execute(
        "INSERT OR IGNORE INTO suppliers(name,folder_path) VALUES('GOLMAX',NULL)",
        [],
    )?;

    conn.execute_batch("INSERT INTO parts(supplier_id,article,original_name,russian_name,unit_weight_kg,tnved_code,oktru_code,is_unconfirmed)
      SELECT o.supplier_id,oi.article,MAX(NULLIF(oi.product_name,'')),MAX(NULLIF(oi.russian_name,'')),MAX(oi.unit_weight_kg),MAX(NULLIF(oi.tnved_code,'')),MAX(NULLIF(oi.oktru_code,'')),1
      FROM order_items oi JOIN orders o ON o.order_id=oi.order_id WHERE trim(oi.article)<>'' AND NOT EXISTS(SELECT 1 FROM parts p WHERE upper(trim(p.article))=upper(trim(oi.article))) GROUP BY o.supplier_id,oi.article;
      UPDATE order_items SET part_id=(SELECT p.part_id FROM parts p WHERE upper(trim(p.article))=upper(trim(order_items.article)) ORDER BY p.part_id LIMIT 1) WHERE part_id IS NULL AND EXISTS(SELECT 1 FROM parts p WHERE upper(trim(p.article))=upper(trim(order_items.article)));
      UPDATE parts SET requires_identification_act=1 WHERE EXISTS(SELECT 1 FROM order_items oi WHERE oi.part_id=parts.part_id AND oi.identification_target=1);
      UPDATE order_items SET identification_target=0 WHERE identification_target=1;")?;
    conn.pragma_update(None, "user_version", CURRENT_VERSION)?;
    Ok(())
}

#[derive(serde::Deserialize)]
struct LegacyClient {
    client_key: String,
    name_ru: String,
    name_en: String,
    address_ru: String,
    address_en: String,
    bin_ru: String,
    bin_en: String,
    bank_ru: String,
    bank_en: String,
}

fn import_legacy_clients(conn: &Connection, json_path: &Path) -> Result<usize> {
    if !json_path.is_file() {
        return Ok(0);
    }
    let bytes = std::fs::read(json_path).map_err(|_| {
        AppError::new(
            ErrorCode::Io,
            "Не удалось прочитать файл клиентов рядом с базой",
        )
    })?;
    let clients: Vec<LegacyClient> = serde_json::from_slice(&bytes).map_err(|_| {
        AppError::new(
            ErrorCode::ImportParse,
            "Файл клиентов имеет неверный формат",
        )
    })?;
    let mut inserted = 0;
    for c in clients {
        if [
            c.client_key.as_str(),
            c.name_ru.as_str(),
            c.name_en.as_str(),
            c.address_ru.as_str(),
            c.address_en.as_str(),
            c.bin_ru.as_str(),
            c.bin_en.as_str(),
            c.bank_ru.as_str(),
            c.bank_en.as_str(),
        ]
        .iter()
        .any(|v| v.trim().is_empty())
        {
            continue;
        }
        conn.execute("INSERT INTO clients(client_key,name_ru,name_en,address_ru,address_en,bin_ru,bin_en,bank_ru,bank_en) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9) ON CONFLICT(client_key) DO UPDATE SET name_ru=excluded.name_ru,name_en=excluded.name_en,address_ru=excluded.address_ru,address_en=excluded.address_en,bin_ru=excluded.bin_ru,bin_en=excluded.bin_en,bank_ru=excluded.bank_ru,bank_en=excluded.bank_en",params![c.client_key,c.name_ru,c.name_en,c.address_ru,c.address_en,c.bin_ru,c.bin_en,c.bank_ru,c.bank_en])?;
        inserted += 1;
    }
    Ok(inserted)
}

pub struct ImportStats {
    pub orders: i64,
    pub parts: i64,
    pub clients: i64,
    pub legacy_clients_added: usize,
}

pub fn import_legacy_database(
    source: &Path,
    target: &Path,
    backup_dir: &Path,
) -> Result<ImportStats> {
    let source = source
        .canonicalize()
        .map_err(|_| AppError::new(ErrorCode::Io, "Не удалось открыть выбранную базу"))?;
    if source
        == target
            .canonicalize()
            .unwrap_or_else(|_| target.to_path_buf())
    {
        return Err(AppError::validation(
            "Нельзя импортировать базу поверх самой себя",
        ));
    }
    let meta = std::fs::metadata(&source)
        .map_err(|_| AppError::new(ErrorCode::Io, "Не удалось открыть выбранную базу"))?;
    if meta.len() == 0 || meta.len() > 2 * 1024 * 1024 * 1024 {
        return Err(AppError::new(
            ErrorCode::FileTooLarge,
            "Размер файла базы не поддерживается",
        ));
    }
    let mut header = [0u8; 16];
    let mut file = std::fs::File::open(&source)
        .map_err(|_| AppError::new(ErrorCode::Io, "Не удалось открыть выбранную базу"))?;
    use std::io::Read;
    file.read_exact(&mut header)
        .map_err(|_| AppError::new(ErrorCode::ImportParse, "Файл базы повреждён"))?;
    if &header != b"SQLite format 3\0" {
        return Err(AppError::new(
            ErrorCode::UnsupportedFile,
            "Выберите SQLite-файл базы ABN Solution",
        ));
    }

    let temp = target.with_extension("importing.db");
    let _ = std::fs::remove_file(&temp);
    let from = Connection::open_with_flags(
        &source,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|_| {
        AppError::new(
            ErrorCode::Database,
            "Не удалось открыть копию базы только для чтения",
        )
    })?;
    let mut to = Connection::open(&temp)?;
    Backup::new(&from, &mut to)?.run_to_completion(
        8,
        std::time::Duration::from_millis(40),
        None,
    )?;
    migrate_to_current(&to)?;
    let client_file = source
        .parent()
        .and_then(Path::parent)
        .map(|root| root.join("ClientsBase").join("clients.json"))
        .unwrap_or_default();
    let legacy_clients_added = import_legacy_clients(&to, &client_file)?;
    let integrity: String = to.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    if integrity != "ok" {
        return Err(AppError::new(
            ErrorCode::Database,
            "Проверка целостности импортируемой базы не пройдена",
        ));
    }
    let stats = ImportStats {
        orders: to.query_row("SELECT count(*) FROM orders", [], |r| r.get(0))?,
        parts: to.query_row("SELECT count(*) FROM parts", [], |r| r.get(0))?,
        clients: to.query_row("SELECT count(*) FROM clients", [], |r| r.get(0))?,
        legacy_clients_added,
    };
    drop(to);
    drop(from);
    std::fs::create_dir_all(backup_dir)
        .map_err(|_| AppError::new(ErrorCode::Io, "Не удалось создать папку резервных копий"))?;
    let previous_backup = if target.exists() {
        let backup = backup_dir.join(format!(
            "abn_solution_before_import_{}.db",
            chrono::Local::now().format("%Y%m%d_%H%M%S")
        ));
        std::fs::copy(target, &backup).map_err(|_| {
            AppError::new(ErrorCode::Io, "Не удалось сохранить резервную копию базы")
        })?;
        Some(backup)
    } else {
        None
    };
    if target.exists() {
        std::fs::remove_file(target)
            .map_err(|_| AppError::new(ErrorCode::Io, "Не удалось заменить базу после импорта"))?;
    }
    if std::fs::rename(&temp, target).is_err() {
        if let Some(backup) = previous_backup {
            let _ = std::fs::copy(backup, target);
        }
        return Err(AppError::new(
            ErrorCode::Io,
            "Не удалось установить импортированную базу; резервная копия сохранена",
        ));
    }
    Ok(stats)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_legacy_order_and_moves_identification_flag_to_catalog_part() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE suppliers(supplier_id INTEGER PRIMARY KEY,name TEXT NOT NULL UNIQUE,folder_path TEXT);
            CREATE TABLE orders(order_id INTEGER PRIMARY KEY,supplier_id INTEGER NOT NULL,order_number TEXT NOT NULL,name TEXT NOT NULL,order_date TEXT,added_at TEXT DEFAULT CURRENT_TIMESTAMP,total_price_usd NUMERIC DEFAULT 0,folder_path TEXT);
            CREATE TABLE parts(part_id INTEGER PRIMARY KEY,supplier_id INTEGER NOT NULL,article TEXT NOT NULL UNIQUE,original_name TEXT NOT NULL,russian_name TEXT,tnved_code TEXT,oktru_code TEXT,unit_weight_kg NUMERIC,is_unconfirmed INTEGER NOT NULL DEFAULT 0);
            CREATE TABLE order_items(order_item_id INTEGER PRIMARY KEY,order_id INTEGER NOT NULL,line_number INTEGER NOT NULL,product_name TEXT NOT NULL,article TEXT NOT NULL,quantity NUMERIC NOT NULL,unit_price_usd NUMERIC NOT NULL,total_price_usd NUMERIC NOT NULL,unit_weight_kg NUMERIC NOT NULL,total_weight_kg NUMERIC NOT NULL,tnved_code TEXT NOT NULL,oktru_code TEXT,russian_name TEXT,identification_target INTEGER NOT NULL DEFAULT 0);
            INSERT INTO suppliers VALUES(1,'GOLMAX',NULL);
            INSERT INTO orders(order_id,supplier_id,order_number,name) VALUES(10,1,'PO-10','synthetic order');
            INSERT INTO order_items(order_item_id,order_id,line_number,product_name,article,quantity,unit_price_usd,total_price_usd,unit_weight_kg,total_weight_kg,tnved_code,identification_target) VALUES(20,10,1,'Synthetic bolt','BOLT-1',2,3.5,7,0,0,'',1);").unwrap();
        migrate_to_current(&conn).unwrap();
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        let (part_id,flag):(i64,i64)=conn.query_row("SELECT p.part_id,p.requires_identification_act FROM parts p JOIN order_items oi ON oi.part_id=p.part_id WHERE oi.order_item_id=20",[],|r|Ok((r.get(0)?,r.get(1)?))).unwrap();
        let target: i64 = conn
            .query_row(
                "SELECT identification_target FROM order_items WHERE order_item_id=20",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let price: f64 = conn
            .query_row(
                "SELECT total_price_usd FROM order_items WHERE order_item_id=20",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let weight: f64 = conn
            .query_row(
                "SELECT unit_weight_kg FROM order_items WHERE order_item_id=20",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(version, CURRENT_VERSION);
        assert_eq!(part_id, 1);
        assert_eq!(flag, 1);
        assert_eq!(target, 0);
        assert_eq!(price, 7.0);
        assert_eq!(weight, 0.0);
    }

    #[test]
    #[ignore = "manual legacy database copy smoke test; set ABN_LEGACY_DB_SMOKE to the OLD database path"]
    fn copies_real_legacy_database_into_temporary_app_data_without_mutating_source() {
        let source =
            std::env::var_os("ABN_LEGACY_DB_SMOKE").expect("set path only for local smoke test");
        let temp = tempfile::tempdir().unwrap();
        let target = temp.path().join("appdata/abn_solution.db");
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        let backup = temp.path().join("appdata/backups");
        let stats = import_legacy_database(Path::new(&source), &target, &backup).unwrap();
        assert!(stats.orders >= 0);
        let migrated = Connection::open(&target).unwrap();
        let version: i64 = migrated
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        let integrity: String = migrated
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, CURRENT_VERSION);
        assert_eq!(integrity, "ok");
    }
}

#[allow(dead_code)]
fn _documented_target_path(path: &Path) -> PathBuf {
    path.to_path_buf()
}
