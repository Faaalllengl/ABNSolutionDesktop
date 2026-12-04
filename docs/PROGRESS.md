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
- Этап 6 — интеграционные и пользовательские проверки, включая запуск Tauri, обмен UI-Rust, миграцию копии legacy-БД и проверку PDFium/документов.
- Затем этапы 7–8: безопасность, release-сборка и установщик согласно промту.

## Принятые решения
- PDF: pdfium-render; Windows runtime нужно включить в поставку приложения.
- XLSX: calamine для чтения и umya-spreadsheet для изменения шаблонов.
- DOCX: подстановка/структурные правки OOXML внутри ZIP на копии шаблона.
- Gemini key: Windows Credential Manager.

## Открытые решения
- NSIS/MSI выбрать до этапа 8; пока в конфигурации включены оба типа, installer не собирался.
- Реальные документы OLD не использовать для fixtures без обезличивания.
- Машинное сравнение DOCX/XLSX с OLD и визуальная проверка — этап 6.
