use std::collections::HashMap;
use std::time::{Duration, Instant};

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::{AppError, ErrorCode, Result};

pub const MAX_TRANSLATION_ITEMS: usize = 20;
pub const TRANSLATION_REQUEST_TIMEOUT: Duration = Duration::from_secs(12);
pub const TRANSLATION_OPERATION_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TranslationItem {
    pub order_item_id: i64,
    pub product_name: String,
    pub russian_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TranslationOutcome {
    pub translated: usize,
    pub failed: usize,
    pub timed_out: bool,
    pub items: Vec<TranslationItem>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct TranslationProviderError;

pub trait TranslationProvider {
    fn translate(
        &mut self,
        original_name: &str,
        timeout: Duration,
    ) -> std::result::Result<String, TranslationProviderError>;
}

#[derive(Default)]
pub struct TranslationCache {
    values: HashMap<String, String>,
}

impl TranslationCache {
    pub fn get(&self, original: &str) -> Option<&str> {
        self.values.get(original).map(String::as_str)
    }

    pub fn insert(&mut self, original: String, translated: String) {
        self.values.insert(original, translated);
    }
}

pub fn build_gemini_prompt(dictionary: &str, original_name: &str) -> String {
    format!(
        "Ты переводишь технические названия запчастей Great Plains с английского на русский. Используй терминологию из словаря. Верни только одно краткое русское название запчасти, без кавычек, пояснений и вариантов перевода.\n\nСЛОВАРЬ:\n{dictionary}\n\nАНГЛИЙСКОЕ НАЗВАНИЕ:\n{original_name}"
    )
}

pub fn translate_order_items(
    conn: &Connection,
    order_id: i64,
    provider: &mut impl TranslationProvider,
) -> Result<TranslationOutcome> {
    translate_order_items_with_deadline(conn, order_id, provider, TRANSLATION_OPERATION_TIMEOUT)
}

fn translate_order_items_with_deadline(
    conn: &Connection,
    order_id: i64,
    provider: &mut impl TranslationProvider,
    operation_timeout: Duration,
) -> Result<TranslationOutcome> {
    let mut statement = conn.prepare(
        "SELECT oi.order_item_id,
                CASE WHEN p.part_id IS NOT NULL THEN p.original_name ELSE oi.product_name END,
                CASE WHEN p.part_id IS NOT NULL THEN p.russian_name ELSE oi.russian_name END,
                oi.part_id
         FROM order_items oi LEFT JOIN parts p ON p.part_id=oi.part_id
         WHERE oi.order_id=?1 ORDER BY oi.line_number",
    )?;
    let rows = statement.query_map([order_id], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, Option<String>>(2)?,
            row.get::<_, Option<i64>>(3)?,
        ))
    })?;
    let mut items = Vec::new();
    let mut part_ids = Vec::new();
    for row in rows {
        let (id, product_name, russian_name, part_id) = row?;
        items.push(TranslationItem {
            order_item_id: id,
            product_name,
            russian_name,
        });
        part_ids.push(part_id);
    }
    let pending = items
        .iter()
        .enumerate()
        .filter(|(_, item)| item.russian_name.as_deref().unwrap_or("").trim().is_empty())
        .map(|(index, _)| index)
        .collect::<Vec<_>>();
    if pending.len() > MAX_TRANSLATION_ITEMS {
        return Err(AppError::validation(format!(
            "За один запуск можно перевести не более {MAX_TRANSLATION_ITEMS} позиций. Разделите заказ и повторите."
        )));
    }
    if pending.is_empty() {
        return Ok(TranslationOutcome {
            translated: 0,
            failed: 0,
            timed_out: false,
            items,
            message: None,
        });
    }

    let deadline = Instant::now() + operation_timeout;
    let mut translated = 0;
    let mut failed = 0;
    let mut timed_out = false;
    for (offset, item_index) in pending.iter().copied().enumerate() {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            failed += pending.len() - offset;
            timed_out = true;
            break;
        }
        let original = items[item_index].product_name.trim().to_owned();
        let translated_value = provider
            .translate(&original, TRANSLATION_REQUEST_TIMEOUT.min(remaining))
            .unwrap_or_default()
            .trim()
            .trim_matches([' ', '\t', '\r', '\n', '"', '\''])
            .to_owned();
        let expired = Instant::now() >= deadline;
        if translated_value.is_empty() {
            failed += 1;
            if expired {
                failed += pending.len() - offset - 1;
                timed_out = true;
                break;
            }
            continue;
        }
        let item_id = items[item_index].order_item_id;
        conn.execute(
            "UPDATE order_items SET russian_name=?1 WHERE order_item_id=?2 AND order_id=?3",
            params![translated_value, item_id, order_id],
        )?;
        if let Some(part_id) = part_ids[item_index] {
            conn.execute(
                "UPDATE parts SET russian_name=?1 WHERE part_id=?2 AND COALESCE(trim(russian_name), '')=''",
                params![translated_value, part_id],
            )?;
        }
        items[item_index].russian_name = Some(translated_value);
        translated += 1;
        if expired {
            failed += pending.len() - offset - 1;
            timed_out = true;
            break;
        }
    }
    Ok(TranslationOutcome {
        translated, failed, timed_out, items,
        message: timed_out.then(|| format!("Перевод прерван по лимиту времени; не переведено позиций: {failed}. Запустите перевод ещё раз.")),
    })
}

pub fn translate_one_cached(
    cache: &mut TranslationCache,
    provider: &mut impl TranslationProvider,
    original: &str,
) -> String {
    let original = original.trim();
    if original.is_empty() {
        return String::new();
    }
    if let Some(value) = cache.get(original) {
        return value.to_owned();
    }
    let translated = provider
        .translate(original, TRANSLATION_REQUEST_TIMEOUT)
        .unwrap_or_default()
        .trim()
        .trim_matches([' ', '\t', '\r', '\n', '"', '\''])
        .to_owned();
    if !translated.is_empty() {
        cache.insert(original.to_owned(), translated.clone());
    }
    translated
}

pub fn external_error() -> AppError {
    let mut error = AppError::new(
        ErrorCode::ExternalService,
        "Не удалось связаться с сервисом перевода",
    );
    error.retryable = true;
    error
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockProvider {
        values: Vec<std::result::Result<String, TranslationProviderError>>,
        timeouts: Vec<Duration>,
        sleep: Duration,
    }
    impl TranslationProvider for MockProvider {
        fn translate(
            &mut self,
            _original_name: &str,
            timeout: Duration,
        ) -> std::result::Result<String, TranslationProviderError> {
            self.timeouts.push(timeout);
            if !self.sleep.is_zero() {
                std::thread::sleep(self.sleep.min(timeout + Duration::from_millis(5)));
            }
            if self.values.is_empty() {
                return Err(TranslationProviderError);
            }
            self.values.remove(0)
        }
    }
    fn db_with_items(count: usize) -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE order_items(order_item_id INTEGER PRIMARY KEY,order_id INTEGER,line_number INTEGER,product_name TEXT,russian_name TEXT,part_id INTEGER);
             CREATE TABLE parts(part_id INTEGER PRIMARY KEY,russian_name TEXT);
             INSERT INTO parts VALUES(50,NULL);"
        ).unwrap();
        for i in 1..=count {
            conn.execute(
                "INSERT INTO order_items VALUES(?1,1,?1,?2,NULL,?3)",
                params![
                    i as i64,
                    format!("Part {i}"),
                    if i == 1 { Some(50_i64) } else { None }
                ],
            )
            .unwrap();
        }
        conn
    }

    #[test]
    fn enforces_pending_limit_before_calling_provider() {
        let conn = db_with_items(MAX_TRANSLATION_ITEMS + 1);
        let mut provider = MockProvider {
            values: vec![],
            timeouts: vec![],
            sleep: Duration::ZERO,
        };
        assert!(translate_order_items(&conn, 1, &mut provider).is_err());
        assert!(provider.timeouts.is_empty());
    }

    #[test]
    fn preserves_partial_translations_and_updates_empty_part_name() {
        let conn = db_with_items(3);
        let mut provider = MockProvider {
            values: vec![
                Ok("\"Перевод 1\"".into()),
                Err(TranslationProviderError),
                Ok("Перевод 3".into()),
            ],
            timeouts: vec![],
            sleep: Duration::ZERO,
        };
        let result = translate_order_items(&conn, 1, &mut provider).unwrap();
        assert_eq!(
            (result.translated, result.failed, result.timed_out),
            (2, 1, false)
        );
        assert_eq!(result.items[0].russian_name.as_deref(), Some("Перевод 1"));
        assert_eq!(
            conn.query_row("SELECT russian_name FROM parts WHERE part_id=50", [], |r| r
                .get::<_, String>(0))
                .unwrap(),
            "Перевод 1"
        );
        assert_eq!(provider.timeouts, vec![TRANSLATION_REQUEST_TIMEOUT; 3]);
    }

    #[test]
    fn operation_deadline_keeps_completed_translation_and_counts_remainder() {
        let conn = db_with_items(3);
        let mut provider = MockProvider {
            values: vec![
                Ok("Перевод".into()),
                Ok("Поздний".into()),
                Ok("Последний".into()),
            ],
            timeouts: vec![],
            sleep: Duration::from_millis(25),
        };
        let result =
            translate_order_items_with_deadline(&conn, 1, &mut provider, Duration::from_millis(15))
                .unwrap();
        assert!(result.timed_out);
        assert_eq!(result.translated, 1);
        assert_eq!(result.failed, 2);
        assert_eq!(result.items[0].russian_name.as_deref(), Some("Перевод"));
        assert!(provider.timeouts[0] <= Duration::from_millis(15));
    }
}
