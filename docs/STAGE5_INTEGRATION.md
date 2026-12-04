# Этап 5 — интеграция React и Rust

## Что подключено

- Tauri 2 runtime, Vite dev/build wiring, локальный CLI и dialog plugin.
- `AppState` открывает отдельное соединение SQLite на операцию; новая база располагается в Tauri AppData, схема имеет `PRAGMA user_version=1`.
- Serde DTO сериализуются в camelCase под контракты TypeScript; единый `AppError` возвращает стабильный code/message/retryable/field.
- Команды покрывают интерфейсные сценарии клиентов, заказов, каталога, актов, импорта PDF/XLSX, вложений, генерации документов и Gemini-перевода. UI вызывает только `src/services/*`; синхронная SQLite/Office/PDF работа запускается через `spawn_blocking`.
- Для первого перевода без сохранённого ключа показывается password-диалог. Значение передаётся Rust-команде и хранится в Windows Credential Manager; ответ команд не возвращает секрет.
- Перенесены шаблоны документов и словарь перевода. Windows x64 PDFium DLL взята из закреплённого релиза; архив и DLL проверены по SHA-256, лицензии включены. См. docs/THIRD_PARTY_NOTICES.md.
- Добавлены CSP и capability main window только с базовыми Tauri permissions и native file dialog.

## Проверки

- `npm run build` — TypeScript и Vite production build прошли.
- `cargo check` и `cargo build` — прошли.
- `cargo test` — 18 passed, 0 failed, включая тест начальной схемы без пользовательских данных.
- `npx tauri info` подтвердил Tauri 2.13.0, Windows WebView2 и конфигурацию приложения.

## Перенесено на этап 6

- Нужен интерактивный smoke test настоящего окна Tauri и React↔Rust IPC.
- Миграция существующей БД должна быть проверена на временной копии; обычный первый запуск создаёт новую пустую БД.
- Нужна функциональная проверка PDFium на синтетическом/обезличенном PDF и проверки импортов/сгенерированных документов на fixtures.
- Существующие deprecated вызовы umya-spreadsheet вычистить при security/quality проходе этапа 7.
- Установщик не создавался; выбор NSIS или MSI остаётся до этапа 8.
