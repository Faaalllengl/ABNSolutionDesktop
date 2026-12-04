# Прогресс миграции

Обновлено: 2026-12-04

## Сделано
- Этап 0 — разведка: OLD HEAD зафиксирован, рабочее дерево чистое, 33 теста прошли с PYTHONDONTWRITEBYTECODE=1. docs/STAGE0_REPORT.md.
- Этап 1 — аудит: сценарии/API, расчёты, модули, SQLite, Gemini, безопасность, библиотечные риски. docs/MIGRATION_AUDIT.md.
- Этап 2 — архитектура: целевые слои, команды и DTO, AppError, AppState, AppData, диалоги, фоновые операции, безопасность файлов и логирование. docs/ARCHITECTURE.md.
- NEW на ветке migration; .gitignore настроен.
- Этап 3 — Rust core: валидация и нормализация, округление/форматирование, сервисы update заказа/каталога, импорт XLSX/PDF, лимитированный translation orchestration, генерация DOCX/XLSX на шаблонах. Синтетические fixtures/golden tests, включая реальное извлечение PDF через Pdfium. См. docs/TEST_RESULTS.md и docs/DEVIATIONS.md.

## Дальше
- Этап 4 — перенос интерфейса на React + TypeScript с визуальным паритетом.
- После этапов 4–8 продолжить интеграцию, миграционные/безопасностные проверки и сборку согласно промту.

## Принятые решения
- PDF: pdfium-render; Windows runtime нужно включить в поставку приложения.
- XLSX: calamine для чтения и umya-spreadsheet для изменения шаблонов.
- DOCX: подстановка/структурные правки OOXML внутри ZIP на копии шаблона.
- Gemini key: Windows Credential Manager.

## Открытые решения
- NSIS/MSI выбрать до этапа 8.
- Реальные документы OLD не использовать для fixtures без обезличивания.
- Машинное сравнение DOCX/XLSX с OLD и визуальная проверка — этап 6.
