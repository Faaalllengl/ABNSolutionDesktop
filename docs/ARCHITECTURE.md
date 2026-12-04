# Целевая архитектура ABNSolution Desktop

Дата: 2026-12-04  
Этап: 2 — архитектура миграции

## 1. Границы слоёв

- **React + TypeScript strict**: страницы, компоненты, формы, локальное состояние UI, фильтры отображения и доступные сообщения. UI не считает бизнес-итоги самостоятельно, не вызывает сеть напрямую и не читает файлы.
- **Frontend service layer**: типизированные функции в src/services вызывают Tauri Commands через invoke; компоненты зависят от сервиса, а не от Rust command names. Только этот слой преобразует Tauri invoke rejection/event payload к frontend-модели ошибок.
- **Tauri Commands**: IPC фасад, проверка и преобразование DTO, извлечение AppState, запуск async-задач, возврат сериализуемого результата или AppErrorDto. Здесь нет SQL/формул/шаблонной логики.
- **Rust services**: доменные операции для orders, parts/catalog, identification acts, import, document generation, translation, database migration и file storage. Валидация и расчёты выполняются здесь.
- **SQLite repository**: запросы параметризованы; соединение открывается на операцию в blocking worker, включает foreign_keys и busy_timeout. Мутация заказа/каталога/акта и связанных строк фиксируется транзакцией.
- **Файловая система**: Rust владеет чтением/записью. Диалоги открытия/сохранения идут через Tauri dialog plugin. Frontend не получает общий fs/shell доступ. Выбранный файл повторно проверяется по пути, расширению, размеру, сигнатуре и архивной структуре.

Основные каталоги: src/components, src/pages, src/hooks, src/services, src/types, src/styles, src/utils; Rust: src-tauri/src/commands, models, services, repositories, utils, плюс lib.rs. На этапе паритета styles.css переносится без визуальных изменений.

## 2. AppState и данные

AppState хранит не открытое соединение, а каталоги/конфигурацию: путь к AppData базе, сервис работы с путями, HTTP-клиент Gemini, secret-store abstraction и реестр текущих фоновых операций. Rust-процесс открывает отдельное SQLite-соединение для каждой операции внутри blocking worker; UI thread не держит соединений и транзакций. При запуске создать директории, открыть/создать базу и выполнить версионированные миграции до показа рабочих страниц.

Предлагаемый путь Windows — appDataDir, который Tauri разрешает для bundle identifier приложения: обычно %APPDATA%\<bundle-id>\. Структура:
- abn_solution.db — база и migrations metadata;
- orders\<order-id>\ — исходный PDF, вложения и сгенерированные документы;
- BaseUpdate\ — импортные/экспортные книги базы;
- backups\ — резервные копии до импорта/миграции;
- logs\ — ротируемый технический журнал.

Это целевая новая директория. OLD не используется как runtime storage. Legacy file_path значения сохраняются при миграции; проверяется их существование, но приложение не переносит/не удаляет пользовательские файлы без отдельного выбора.

Ключ Gemini хранится за пределами БД и frontend storage. Интерфейс настроек может отправить новый ключ ровно один раз в Rust, а запросы перевода получают его из secret store. Команды никогда не возвращают значение ключа, только configured: bool и выбранную модель. Рекомендация — Windows Credential Manager; файл под ACL в AppData остаётся альтернативой и требует решения владельца продукта.

### DTO модели

В Rust модели реализуются Serde, внешние ключи JSON — camelCase; TypeScript типы соответствуют им.

| Модель | Основные поля |
|---|---|
| Client | clientId, clientKey, nameRu/nameEn, addressRu/addressEn, binRu/binEn, bankRu/bankEn |
| OrderSummary | orderId, orderNumber, name, addedAt, totalPriceUsd, supplierName |
| Order | поля summary + orderDate, clientId, contractNumber/date, deliveryCity, packing, items, tasks, documents |
| OrderItem | orderItemId, lineNumber, partId?, productName, russianName?, article, quantity, unitPriceUsd, totalPriceUsd, unitWeightKg?, totalWeightKg?, tnvedCode?, oktruCode?, identificationRequirement, identificationActNames |
| Part | partId, supplierId, article, originalName, russianName?, unitWeightKg?, tnvedCode?, oktruCode?, isUnconfirmed, requiresIdentificationAct, identificationActNames? |
| OrderTask | taskId?, title, isCompleted, completedAt? |
| Document | documentId, orderId, documentType enum, fileName, stored path or legacy path, addedAt |
| IdentificationAct | actId, name, createdAt, partCount?, parts? |
| TranslationResult | translated, failed, timedOut, items, message? |
| GeneratedDocuments | created document metadata, warnings |
| ImportSummary | inserted/updated/attached/skipped counts; no raw uploaded bytes |

Опциональные поля представлять как Option<T>/T | null без подмены пустой строки там, где различие None и "" влияет на старое поведение. SQLite NUMERIC сейчас проходит через Python float; Rust DTO использует f64 на вычислениях, не переносит расчёты в TypeScript. Python-compatible round helper входит в domain math. Даты передавать как ISO-строки и парсить на Rust стороне.

### Единая ошибка

Все команды возвращают Result<T, AppErrorDto>. Ошибка имеет:
- code: стабильный enum-код;
- message: безопасное сообщение для пользователя на русском;
- operationId?: UUID для связи с журналом;
- retryable: bool;
- field?: имя невалидного поля;
- details?: только обезличенные структурированные значения, без исходного исключения/пути/содержимого документа/ключа.

Коды: validation, notFound, conflict, unsupportedFile, fileTooLarge, invalidSignature, importParse, database, io, externalService, timeout, cancelled, internal. Rust внутреннюю причину сохраняет в журнале только после удаления секретов/персональных данных; внешний текст не строится из сырого error.to_string().

## 3. Командный контракт

Все операции ниже зарегистрированы как уникальные Tauri Commands. Входы/выходы — typed DTO; ошибки — общий AppErrorDto. Имена в колонке — внешнее IPC имя; TypeScript сервисы дают camelCase wrappers.

| Command | Вход | Выход | Доменные ошибки |
|---|---|---|---|
| app_get_status | нет | готовность БД, версия схемы, configured translation | database, internal |
| clients_list | нет | Client[] | database |
| orders_list | нет | OrderSummary[] | database |
| order_get | orderId | Order | notFound, database |
| order_import_pdf | данные формы заказа; системный диалог выбора PDF | созданный Order + ImportSummary | validation, unsupportedFile, fileTooLarge, invalidSignature, importParse, conflict, io, database |
| order_update | OrderUpdateDto (поля заказа, items, tasks) | пересчитанный Order | validation, notFound, conflict, database |
| order_delete | orderId | folderDeleted | notFound, io, database |
| order_item_delete | orderId, orderItemId | новый totalPriceUsd | notFound, database |
| order_set_identification_targets | orderId, orderItemIds[] | selected, flaggedPartIds[] | validation, notFound, database |
| order_import_identification_targets | orderId; выбор XLSX через dialog | ImportSummary | unsupportedFile, fileTooLarge, invalidSignature, importParse, notFound, database |
| order_document_add | orderId, documentType; выбор файла через dialog | Document | validation, notFound, unsupportedFile, fileTooLarge, invalidSignature, io, database |
| order_generate_documents | orderId | GeneratedDocuments | validation, notFound, io, database |
| order_translate | orderId, operationId | TranslationResult | notFound, validation, externalService, timeout, database |
| catalog_search | query? | Part[] | database |
| catalog_update_part | partId, PartUpdateDto | Part | validation, notFound, conflict, database |
| catalog_set_act_requirement | partId, required | Part | validation, notFound, database |
| catalog_create_update_template | mode: new or missing | созданный файл/строки шаблона | validation, io, database |
| catalog_import_update | выбор XLSX через dialog | ImportSummary | unsupportedFile, fileTooLarge, invalidSignature, importParse, io, database |
| acts_list | нет | IdentificationAct[] | database |
| act_get | actId | IdentificationAct with parts | notFound, database |
| act_create | name | IdentificationAct | validation, conflict, database |
| act_delete | actId | success | notFound, database |
| act_add_part | actId, partId | added | notFound, conflict, database |
| act_remove_part | actId, partId | success | database |
| act_import_xlsx | actId; выбор XLSX через dialog | ImportSummary | unsupportedFile, fileTooLarge, invalidSignature, importParse, notFound, database |
| translation_settings_get | нет | configured, model; без ключа | internal |
| translation_secret_set | ключ + model? (ввод/передача только Rust boundary) | configured | validation, internal |
| translation_secret_clear | нет | configured=false | internal |

Для команд, принимающих файлы, окно выбора предпочтительно открывается из Rust-side dialog plugin и операция получает PathBuf непосредственно из результата выбора. Это избегает доверия произвольной строке пути из UI. Rust затем повторно канонизирует путь и проверяет содержимое. Если в UI используется JS dialog API, разрешение dialog выдаётся только main window, широкие fs scopes не добавляются, а команда всё равно проверяет файл до чтения.

### Размещение кода команд и сервисов

| Область | Commands | Rust service/repository |
|---|---|---|
| Заказы | list/get/import/update/delete/item delete/targets/documents/generate/translate | order_service, order_repository, pdf_import, document_service, translation_service |
| Каталог | search/update/flag/template/import | catalog_service, catalog_repository, xlsx_import/export |
| Акты | list/get/create/delete/add/remove/import | identification_service, act_repository |
| Приложение/настройки | status, translation settings | app_service, secret_store |
| Инфраструктура | общие аргументы и состояния | db, file_guard, errors, progress |

Commands — тонкая граница IPC; транзакции/SQL не размещать в React/commands. Сервисы возвращают доменные типы и ошибки; преобразование ошибки в AppErrorDto выполняется на границе.

## 4. Фоновые операции и прогресс

Tauri async command возвращает Promise UI, однако синхронные SQLite, ZIP, PDF/XLSX/DOCX операции не выполнять непосредственно на async executor. Command валидирует/копирует owned input, затем запускает работу через tauri::async_runtime::spawn_blocking. Сетевой Gemini-клиент использует async HTTP; SQLite-транзакции для результата выполняются в blocking worker.

Длительные операции: PDF импорт, XLSX импорт/пополнение, DOCX/XLSX генерация, перенос/резервирование БД и перевод. Command получает или генерирует operationId и передаёт его в progress event. Событие operation-progress: {operationId, kind, phase, completed, total, messageCode}; без содержимого файла и без имени клиента/детали. UI подписывается перед запуском, фильтрует по operationId и снимает listener при размонтировании. Команда в конце возвращает итоговый DTO. Ошибка оставляет доступный журнал по operationId; перевод сохраняет выполненные результаты и возвращает translated/failed/timedOut, как эталон.

Прогресс перевода — завершено/всего позиций, с учётом ограничений 20/12s/60s. Генерация сообщает этап/число завершённых документов. Для импортов допустимы стадии validate/read/parse/commit, не проценты, пока их нельзя надёжно оценить.

## 5. Frontend сервисы и UI состояние

src/services разделён по доменам: orders.ts, catalog.ts, identificationActs.ts, documents.ts, settings.ts и tauri.ts. В каждом методе — строго типизированный invoke; общая функция invokeApp переводит reject в AppErrorDto и формирует correlation id. React компоненты не импортируют invoke напрямую.

Локальные данные, не относящиеся к базе (задачи главного экрана и настройки отображения таблицы заказа), могут остаться в localStorage ради паритета. Это не источник бизнес-данных и не место для API key, файлов, базы или чувствительной информации. Стили исходного styles.css переносятся без изменений до завершения паритета.

## 6. Диалоги, доступ к файлам и Tauri permissions

Dialog plugin обеспечивает выбор входного файла/папки и целевого файла. Для каждой операции задать фильтры расширений как помощь пользователю, но не считать фильтр защитой. Backend проверяет путь/тип/размер/сигнатуру и структуру архива; для DOCX/XLSX сохраняются лимиты количества ZIP entries и распакованного размера. Заказные пути строятся из внутреннего AppData root и безопасных сегментов; перед удалением canonical parent обязан совпадать с ожидаемой папкой приложения.

Capabilities только для окна main. Разрешить необходимое invoke/event и native dialog; не подключать shell plugin, универсальные fs read/write permissions, localhost plugin или произвольные команды запуска. При JS dialog file selection не расширять scope к Home/диску целиком; Rust проверяет тип и размер до чтения. CSP ограничивает default/script/style/connect/image по локальной сборке и IPC. Gemini вызывается из Rust, поэтому connect-src WebView не открывает произвольный интернет. Точные значения CSP и минимальные plugin permissions закрепить на этапе 7 после формирования реального набора плагинов.

Источники Tauri: [Commands, async calls and errors](https://v2.tauri.app/develop/calling-rust/), [Rust-to-frontend events and listeners](https://v2.tauri.app/develop/calling-frontend/), [native dialog plugin](https://v2.tauri.app/plugin/dialog/), [capabilities](https://v2.tauri.app/security/capabilities/), [plugin permissions and scopes](https://v2.tauri.app/learn/security/using-plugin-permissions/), [filesystem scopes](https://v2.tauri.app/plugin/file-system/), [CSP](https://v2.tauri.app/security/csp/).

## 7. Логирование и внешняя сеть

Журнал находится в Tauri appLogDir с ограничением размера/ротацией. Записываются код события, operationId, команда, длительность, число обработанных строк и безопасный класс ошибки. Не логировать Gemini key, URL запроса (ключ старого API передаётся в query), тело/текст Gemini, PDF/XLSX строки, данные клиента, полный путь пользователя или JSON заказа. Сырые ошибки сторонних библиотек приводить к внутреннему коду; UI получает короткое русское сообщение. Для Gemini задать connect/read timeout в рамках общего 60-секундного deadline и ограничить до 20 pending позиций.

Команды настроек только возвращают факт configured и model. Передача нового ключа односторонняя; не сохранять его в localStorage, SQLite, сборочные env, исходник, fixtures, журнал или installer. Тесты используют mock secret store и сетевой клиент.

## 8. Ограничения и решения до реализации

- Архитектурный слой не фиксирует конкретную PDF/XLSX/DOCX библиотеку до прототипа; рекомендации и риски приведены в MIGRATION_AUDIT.md.
- Secret-store выбран на уровне интерфейса; backend storage окончательно зависит от ответа владельца продукта: Windows Credential Manager (рекомендовано) или ACL-файл в AppData.
- Legacy database import принимает только выбранный файл и делает копию/backup; прямой доступ к OLD runtime database исключён.
- В командах удаления папки должны применяться те же границы каталога, что у сервиса файлов; ошибка файловой очистки возвращает отдельный результат, не скрывая факт удаления DB record.
- Неизвестные значения enum документа отклоняются с validation error; исходные document types остаются contract_original, contract_signed, invoice, packing, gtd, permit, other.

После этапов 1–2 требуется остановка для одобрения аудита, архитектуры и решений по библиотекам/хранению ключа. Этап 3 не начинать до такого подтверждения.
