# Этап 8: Windows release и NSIS

Дата: 2026-12-04.

## Конфигурация

- Product: `ABN Solution`, version `0.1.0`, identifier `com.abnsolution.desktop`.
- Bundle target: NSIS x64. Установка — `currentUser`, без elevation и системных прав администратора.
- Installer/uninstaller используют Windows icon `icons/icon.ico`.
- WebView2: silent `downloadBootstrapper`; на системе без Evergreen Runtime потребуется интернет. Offline installer не включён.
- Подпись кода не выполнялась — вне задачи.

## Сборка и запуск

Команда: `npx tauri build --bundles nsis`.

Результат: `src-tauri/target/release/bundle/nsis/ABN Solution_0.1.0_x64-setup.exe`, 9,015,407 байт, SHA-256 `04AFCF3B4D1631D36756A6AD10054D87F15C61E9DC7F8E07A6BAA6EB59B2EF04`.

Установщик проверен silent per-user install в каталоге с кириллицей `C:\Users\Lenovo\AppData\Local\Programs\ABN Solution Кириллица`. Запущенное окно имело заголовок `ABN Solution`. До запуска SQLite базы не было; первый старт создал базу schema v2, `PRAGMA integrity_check` вернул `ok`, количество заказов равно 0. Затем smoke-test установка штатно удалена, созданная пустая тестовая БД очищена.

Поставленный комплект содержал приложение, три офисных шаблона, словарь и PDFium DLL с лицензиями. Python-файлов не обнаружено. Установщик 9 MB использует скачиваемый WebView2 bootstrapper; проверка чистой машины без WebView2 не выполнялась, потому что на хосте runtime уже был установлен.

## Повторная сборка

Из корня проекта выполнить `npm ci`, затем `npx tauri build --bundles nsis`. Для сборки требуется Windows toolchain, WebView2 SDK/runtime для локального запуска и NSIS (Tauri CLI может запускать bundler NSIS). Финальный установщик появляется в `src-tauri/target/release/bundle/nsis/`.
