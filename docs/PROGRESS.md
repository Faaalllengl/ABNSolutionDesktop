# Прогресс миграции

Обновлено: 2026-12-04

## Сделано
- Этап 0 — разведка: OLD HEAD зафиксирован, рабочее дерево чистое, 33 теста прошли с PYTHONDONTWRITEBYTECODE=1. docs/STAGE0_REPORT.md.
- Этап 1 — аудит: сценарии/API, расчёты, модули, SQLite, Gemini, безопасность, библиотечные риски. docs/MIGRATION_AUDIT.md.
- Этап 2 — архитектура: целевые слои, команды и DTO, AppError, AppState, AppData, диалоги, фоновые операции, безопасность файлов и логирование. docs/ARCHITECTURE.md.
- NEW на ветке migration; .gitignore настроен.
- Этап 3 — Rust core: валидация и нормализация, округление/форматирование, сервисы update заказа/каталога, импорт XLSX/PDF, лимитированный translation orchestration, генерация DOCX/XLSX на шаблонах. Синтетические fixtures/golden tests, включая реальное извлечение PDF через Pdfium. См. docs/TEST_RESULTS.md и docs/DEVIATIONS.md.
- Этап 4 — интерфейс переведён на React + TypeScript: главная, заказы, каталог и акты; состояния загрузки/ошибок, поиск, редактирование, импорты и файловые сценарии через сервисный слой. Сверка со старым UI и адаптивного состояния описана в docs/STAGE4_VISUAL.md. Стили OLD перенесены без изменения исходного styles.css.
- Этап 5 — подключена оболочка Tauri 2, типизированные Serde DTO, AppState/AppData, версионированная SQLite схема и Tauri Commands для сценариев UI; файловые операции и Gemini идут через Rust, ключ хранится в Windows Credential Manager. Добавлены CSP/capability baseline, шаблоны, лицензии и проверенная Windows x64 PDFium DLL. Проверки: `cargo check`, `cargo build`, `cargo test` (18 passed), `npm run build`; предупреждения deprecated в umya-spreadsheet остаются до этапа 7. Подробности — docs/STAGE5_INTEGRATION.md.

## Дальше
- Этап 6 — завершён: Tauri запускался в dev режиме, UI-Rust IPC проверен, миграция OLD БД прошла на временной копии с integrity_check, PDFium извлёк строки синтетического PDF; Rust DOCX/XLSX семантически совпали с OLD Python на одинаковых синтетических данных. Rust tests: 19 passed, 1 ignored. Результаты — docs/STAGE6_TESTS.md и docs/TEST_RESULTS.md.
- Этап 7 — завершён: CSP и capabilities сокращены до нужных ресурсов/диалогов, устаревшие Rust API и clippy lint-ы исправлены; проверены зависимости, отсутствие Python, shell/eval, секретов и npm advisories. `cargo clippy -D warnings`, `cargo test`, TypeScript и frontend build проходят. Cargo Audit и ESLint не установлены и зафиксированы как ограничения (глобально не устанавливались). Подробности — docs/STAGE7_SECURITY.md.
- Этап 8 — завершён: собран NSIS x64 для текущего пользователя, silent WebView2 bootstrapper; тестовая установка и первый запуск проверены из пути с кириллицей. Создана пустая БД schema v2 с `integrity_check=ok`. Подробности — docs/STAGE8_RELEASE.md.

## Итог
- Миграция и сборка завершены; migration report создан. Остались только перечисленные ручные проверки/ограничения. Push в NEW REPO не выполнялся и ожидает отдельного подтверждения пользователя.

## Принятые решения
- PDF: pdfium-render; Windows runtime нужно включить в поставку приложения.
- XLSX: calamine для чтения и umya-spreadsheet для изменения шаблонов.
- DOCX: подстановка/структурные правки OOXML внутри ZIP на копии шаблона.
- Gemini key: Windows Credential Manager.

## Открытые решения
- NSIS/MSI выбрать до этапа 8; пока в конфигурации включены оба типа, installer не собирался.
- Реальные документы OLD не использовать для fixtures без обезличивания.
- Автоматизированное семантическое сравнение DOCX/XLSX завершено в этапе 6. Визуальную проверку страниц документов в офисном приложении следует пройти вручную.
