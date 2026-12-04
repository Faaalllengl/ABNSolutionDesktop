# Результаты этапа 3: бизнес-логика Rust

Обновлено: 2026-12-04. Эталонные входы/выходы синтетические; реальные документы, база и секреты OLD не читались и не включались в репозиторий.

## Критерии сравнения сгенерированных документов

Байтовое равенство ZIP-файлов не используется: порядок записей, сжатие, timestamps и XML serialization различаются. Для одинакового шаблона и одинаковых синтетических данных сравниваются значения/текст, формулы, структура таблиц, ключевое форматирование, merged ranges и drawings/media. Визуальное сравнение в одном офисном движке запланировано для этапа 6.

## Проверки

| Область | Проверка | Результат |
|---|---|---|
| Сборка Rust core | `cargo test` | 17 passed, 0 failed; есть warnings об устаревших API umya-spreadsheet и одном неиспользуемом helper — устранять при hardening (этап 7). |
| Валидация заказа/детали | OLD Python JSON fixtures: пустые/null, кириллица, нулевой вес, граничные числа, ошибки | Нормализованные значения совпали для покрытых кейсов. |
| Форматирование | Python golden: даты, имена сумм, безопасные имена файлов; отдельная проверка `round` на binary-float tie cases | Совпало на покрытых кейсах. Decimal не подменялся: повторён float + Python ties-to-even на binary value. |
| XLSX импорт | Синтетическая XLSX создана в NEW, результат OLD `import_base_update` зафиксирован в JSON | Строки Rust совпали с Python эталоном, включая алиасы заголовков/числа. |
| PDF импорт | Синтетический Great Plains PDF создан в NEW; Rust извлечение выполнено через официальный Windows Pdfium runtime во временном каталоге | Две извлечённые строки совпали с `pdf_golden.json`: артикулы, описание, quantity и source_price. |
| PDF расчёты | Unit tests для округления цены, обогащения совпавшей/несовпавшей детали, пустых legacy значений и total weight | Прошли. |
| Перевод | Mock provider: лимит 20 pending, сохранение частичного результата, пустой перевод, операция deadline | Прошли. Живой Gemini endpoint/учётные данные не использовались. |
| SQLite update services | In-memory DB, обновление заказа/задач и каталога | Пройдено. Рабочая БД OLD не открывалась. |
| DOCX | Копия project template в NEW, синтетические данные, 20 позиций (проверка расширения строк), плейсхолдеры, итог, 9pt/keepLines, OOXML validity via package parsing | Rust smoke/structural test прошёл. Сравнение рендера Office и Python-generated DOCX остаётся этапу 6. |
| XLSX generation | Копии project templates в NEW, синтетические значения, formulas, gross-weight text, drawings/rels | Rust smoke/structural test прошёл. Визуальный render comparison остаётся этапу 6. |

## Точность чисел

Для итогов/цен используется совпадение до 2 decimal places, для веса — до 3, как в Python алгоритмах. Промежуточные float операции сохраняют исходный порядок, а округление реализует Python `round` для бинарного float, включая ties-to-even. Эталонные вычисленные значения сравниваются точно после этого округления; допуска на дополнительную разницу не вводилось.

## Остаётся проверить

- PDF с реальными переносами, шрифтами и вариантами раскладки Great Plains (без добавления коммерческих документов в fixtures).
- Генерацию Rust и OLD Python на идентичном синтетическом документном наборе с машинным сравнением всех ячеек/абзацев.
- Визуальное сравнение DOCX/XLSX в одном и том же офисном движке.
- Более широкий набор бизнес-сценариев (CRUD каталога/актов, импорт изменений в SQLite, загрузка/валидация каждого формата) в последующих этапах интеграции/тестирования.

## Результаты этапа 6

Полный интеграционный чек-лист, ограничения автоматизации и ручные сценарии: [STAGE6_TESTS.md](STAGE6_TESTS.md).

- Rust: `cargo test --manifest-path src-tauri/Cargo.toml` — 19 passed, 0 failed, 1 ignored. Ignored test — отдельный legacy DB smoke test, запускался отдельно на временной копии OLD БД и прошёл.
- Frontend: `npm run build` — успешно.
- Интеграция: `npx tauri dev` — приложение запустилось; Home отобразился; IPC для пустых списков заказов/клиентов завершился без ошибок. Исправлен watcher Vite, исключающий `src-tauri/target`.
- Legacy DB: импорт на временной копии завершился успешно; `PRAGMA integrity_check` вернул `ok`, schema `user_version=2`. Исходная OLD DB открывалась только для чтения; тестовая копия автоматически удалена.
- PDFium: проверено извлечение двух строк из синтетического PDF; значения и артикулы совпали с эталоном.
- DOCX/XLSX: генераторы OLD Python и Rust выполнены на одинаковых синтетических данных. Сравнение DOCX абзацев/таблиц и XLSX значений/типов ячеек/формул/объединений показало полное совпадение. В ходе сверки исправлены формулы XLSX, фиксированные строки итогов, тип строкового TNVED-кода и обработка шаблонов DOCX.
- Офисное визуальное сравнение итоговых документов и live Gemini/API сетевые ошибки не автоматизировались; см. ручной чек-лист в STAGE6_TESTS.md.

## Проверки этапа 7

- `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` — успешно, предупреждений/ошибок нет.
- `cargo test --manifest-path src-tauri/Cargo.toml` — 19 passed, 0 failed, 1 ignored; ignored migration smoke ранее выполнен отдельно и прошёл.
- `npm run build` и `npx --no-install tsc --noEmit -p tsconfig.app.json` — успешно.
- `npm audit --audit-level=moderate` — 0 vulnerabilities.
- `cargo audit` недоступен: cargo-audit не установлен. ESLint недоступен: нет локальной установки/конфига. Глобальные установки не выполнялись.
- Tauri dev стартовал с минимизированным capability и CSP; процесс корректно остановлен.
- Ручная инвентаризация зависимостей не выявила неиспользуемых: Cargo/NPM runtime и build зависимости имеют ссылки из кода/конфигурации.
- Проверка git-tracked файлов: 0 секретных файлов, 0 Python-файлов, 0 совпадений с API-key шаблоном, 0 shell/eval ссылок.
- Подробнее: [STAGE7_SECURITY.md](STAGE7_SECURITY.md).

## Проверки этапа 8

- `npx tauri build --bundles nsis` — успешно; Release x64 app и NSIS installer собраны.
- NSIS target настроен как per-user (`currentUser`), silent WebView2 `downloadBootstrapper`, installer/uninstaller используют `icons/icon.ico`, язык выбирается по системе (Russian/English).
- Установщик запущен без elevation в `C:\Users\Lenovo\AppData\Local\Programs\ABN Solution Кириллица`. Установленное приложение запущено; окно имело заголовок `ABN Solution`.
- До запуска `abn_solution.db` отсутствовала. Первый запуск создал schema version 2; SQLite `integrity_check=ok`, заказов 0.
- Установленная папка содержала Tauri executable, шаблоны DOCX/XLSX, translation dictionary, PDFium DLL и лицензии; Python-файлов не найдено.
- Smoke-test приложение удалено через штатный NSIS uninstaller; созданная им пустая тестовая DB удалена. Исходные пользовательские данные не затронуты.
- Установщик: `src-tauri/target/release/bundle/nsis/ABN Solution_0.1.0_x64-setup.exe`, размер 9,015,407 байт; SHA-256 `04AFCF3B4D1631D36756A6AD10054D87F15C61E9DC7F8E07A6BAA6EB59B2EF04`.
- WebView2 уже был установлен на машине, поэтому скачивание bootstrapper на чистой системе не проверялось.
