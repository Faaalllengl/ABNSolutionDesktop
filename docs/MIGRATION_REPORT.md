# Отчёт о миграции ABNSolution

Дата: 2026-12-04. NEW PROJECT: `C:\Users\Lenovo\Desktop\projects\ABNSolutionDesktop`.

## Выполнено

- Перенесены интерфейсы Home, Order, Base и Acts на React + TypeScript + Vite; исходный `styles.css` сохранён без стилевых правок.
- Реализованы Rust бизнес-логика, валидация и Python-compatible округление, SQLite сервисы и схема, PDF/XLSX импорт, перевод Gemini, создание и импорт актов, генерация DOCX/XLSX из исходных шаблонов.
- Tauri 2 связывает UI с Rust через typed commands/DTO и единый формат ошибок. Файловые операции и длительная обработка остаются в Rust; рабочая база и пользовательские файлы хранятся в AppData.
- Импорт legacy базы создаёт временную копию read-only источника, мигрирует и проверяет её, сохраняет резервную копию текущей новой БД перед заменой.
- Gemini key хранится в Windows Credential Manager; файловые загрузки проверяются по размеру, расширению и сигнатуре.
- PDFium Windows runtime, лицензии, шаблоны и словарь включены в NSIS поставку.
- Архитектура, аудит, тесты, отклонения и релиз описаны в документации ниже.

## Архитектура и решения

- Frontend: React, strict TypeScript, Vite.
- Desktop/backend: Tauri 2, Rust, Serde, SQLite.
- PDF: `pdfium-render`; XLSX чтение: `calamine`; XLSX шаблоны: `umya-spreadsheet`; DOCX: структурная подстановка в OOXML внутри ZIP.
- Перевод: Gemini endpoint, лимит до 20 ожидающих позиций, timeout вызова 12 секунд и общий deadline 60 секунд.
- Установщик NSIS x64: установка текущему пользователю; WebView2 — silent download bootstrapper.

Подробные документы: [MIGRATION_AUDIT.md](MIGRATION_AUDIT.md), [ARCHITECTURE.md](ARCHITECTURE.md), [TEST_RESULTS.md](TEST_RESULTS.md), [DEVIATIONS.md](DEVIATIONS.md), [PROPOSALS.md](PROPOSALS.md), [STAGE6_TESTS.md](STAGE6_TESTS.md), [STAGE7_SECURITY.md](STAGE7_SECURITY.md), [STAGE8_RELEASE.md](STAGE8_RELEASE.md).

## Проверки

- OLD Python suite на этапе разведки: 33 теста прошли; OLD оставался read-only.
- `cargo test --manifest-path src-tauri/Cargo.toml`: 19 passed, 0 failed, 1 ignored. Игнорируемый DB smoke test отдельно прошёл на временной копии базы OLD.
- `cargo clippy --all-targets -- -D warnings`: успешно.
- `npm run build`, `npx --no-install tsc --noEmit -p tsconfig.app.json`: успешно.
- `npm audit --audit-level=moderate`: 0 vulnerabilities.
- Семантическое сравнение Rust и Python генераторов на одинаковых синтетических данных: DOCX абзацы и таблицы совпали; XLSX ячейки, типы, формулы и merged ranges совпали.
- PDFium извлёк обе строки синтетического Great Plains PDF по golden reference.
- Tauri dev и установленный NSIS app прошли smoke checks. Installed first run создал пустую schema v2 DB, SQLite integrity check — `ok`.
- Установленный комплект не содержал Python; tracked source не содержит секретных файлов, API key matches, shell/eval вызовов.

Инструмент `cargo-audit` и ESLint отсутствуют; глобальная установка не выполнялась. Поэтому их аудит/линт не заявляются как пройденные. NPM audit прошёл.

## Известные ограничения и оставшиеся ручные проверки

- Машинное сравнение PDF покрывает синтетический документ, но не все реальные варианты Great Plains. Нужно расширить golden набор обезличенными примерами.
- Визуальный осмотр DOCX/XLSX в одном офисном движке не завершён; документные данные и структура совпали машинно.
- Полный ручной CRUD/импорт интерфейсный чек-лист, живой Gemini, неверный ключ, сеть/таймаут, сценарий чистой Windows без WebView2 и сетевой bootstrapper остаются для ручной проверки. Список — в `docs/STAGE6_TESTS.md`.
- Подпись кода не настроена и не входит в задачу.
- Изолированная папка AppData от Stage6 migration smoke (`%APPDATA%\com.abnsolution.stage6test`) осталась: в ней пустая тестовая база и пустые подкаталоги. Локальная автоматическая проверка отклонила и адресное удаление тестовой БД; оригинальная пользовательская база не затронута.
- Перед первой миграцией пользовательской базы нужно иметь её резервную копию; smoke test проходил на временной копии OLD.

## Отклонения

Изменений подтверждённых бизнес-формул на пройденных golden cases не обнаружено. Непроверенные форматы и сценарии перечислены в [DEVIATIONS.md](DEVIATIONS.md); семантический parity документных генераторов завершён на synthetic inputs.

## Сборка

1. Установить Node/npm, Rust Windows toolchain и WebView2 Runtime.
2. В корне проекта: `npm ci`.
3. Проверки: `npm run build`, `cargo test --manifest-path src-tauri/Cargo.toml`, `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`.
4. NSIS: `npx tauri build --bundles nsis`.

Артефакт: `src-tauri/target/release/bundle/nsis/ABN Solution_0.1.0_x64-setup.exe` (SHA-256 приведён в `docs/STAGE8_RELEASE.md`).

## Состояние репозитория

Миграция и NSIS smoke test завершены. Push в NEW REPO не выполнялся. Ожидаю отдельного подтверждения перед push.
