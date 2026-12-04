use std::path::PathBuf;

pub struct AppState {
    pub db_path: PathBuf,
    pub data_dir: PathBuf,
    pub resource_dir: PathBuf,
}

#[cfg(test)]
mod tests {
    #[test]
    fn initial_schema_bootstraps_without_user_data() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        conn.execute_batch(include_str!("../migrations/001_initial.sql"))
            .unwrap();
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        let supplier_count: i64 = conn
            .query_row("SELECT count(*) FROM suppliers", [], |row| row.get(0))
            .unwrap();
        let client_count: i64 = conn
            .query_row("SELECT count(*) FROM clients", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, 1);
        assert_eq!(supplier_count, 1);
        assert_eq!(client_count, 0);
    }
}
