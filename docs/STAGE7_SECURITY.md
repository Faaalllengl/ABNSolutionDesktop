# Этап 7: оптимизация и безопасность

Дата: 2026-12-04.

## Изменения

- Tauri CSP ограничивает default, script, style и connect источники локальным приложением и Tauri IPC. `unsafe-inline` удалён из `style-src`; фронтенд не использует inline style attributes.
- Capability приложения ограничен системными диалогами `dialog:allow-open` и `dialog:allow-save`. `core:default` удалён. FS, shell и HTTP плагины Tauri не подключены.
- Существующая валидация выбранных файлов сохраняет лимит размера 25 MiB, проверку расширения/сигнатуры и структуру Office ZIP с ограничением количества записей и суммарного распакованного размера.
- Gemini key хранится в Windows Credential Manager. В репозитории нет `.env`, ключевых файлов или обнаруженных строк API key. Код не вызывает shell/`std::process::Command` и не исполняет eval.
- Заменены deprecated API umya-spreadsheet на текущие API; убран неиспользуемый helper; provider ошибок перевода имеет отдельный тип. Clippy auto-fixes проверены тестами.
- Ручная проверка Cargo/NPM-манифестов и ссылок в исходниках не обнаружила неиспользуемых зависимостей. `cargo-machete` не установлен.

## Проверки

| Проверка | Результат |
|---|---|
| `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` | Успешно. |
| `cargo test --manifest-path src-tauri/Cargo.toml` | 19 passed, 0 failed, 1 ignored. Ignored migration smoke test отдельно прошёл. |
| `npm run build` | Успешно: TypeScript build + Vite production bundle. |
| `npx --no-install tsc --noEmit -p tsconfig.app.json` | Успешно. |
| `npm audit --audit-level=moderate` | 0 vulnerabilities. |
| Tauri запуск с сокращённым capability | Dev приложение успешно собрано и запущено, затем остановлено. |
| tracked-file инвентаризация | 0 Python-файлов, секретных файлов, совпадений с API key regex и shell/eval вызовов. |

## Инструменты, которых нет

- `cargo audit` запустить нельзя: подкоманда `cargo-audit` не установлена.
- ESLint запустить нельзя: ESLint отсутствует в локальных зависимостях и не задан скрипт/конфигурация.
- `cargo-machete` отсутствует; ненужные зависимости проверены вручную по использованию исходников и build/config.

Ничего не устанавливалось глобально. Если эти инструменты обязательны для release policy, потребуется локально добавить соответствующие tooling зависимости перед финальной проверкой.

## Проверка состава проекта

Установщик ещё не собирался, поэтому аудит окончательного installer payload относится к этапу 8. В source/config текущей сборки нет Python-файлов, локального HTTP-сервера или секретов; frontend uses Vite dev server только в development, а release `frontendDist` указывает на собранный `dist`. Подпись кода остаётся вне задачи.
