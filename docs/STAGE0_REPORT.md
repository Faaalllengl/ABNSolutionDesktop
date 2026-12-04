# Отчёт этапа 0 — разведка

Дата: 2026-12-04 (Asia/Yekaterinburg)

## Репозитории

- OLD: `C:\Users\Lenovo\Desktop\Работа\ABNSolution`; ветка `main`, HEAD `cdaed5ee48c0772fc2ad3376387366adcab691f1`, рабочее дерево чистое (`git status --short` пуст). Remote `origin`: `https://github.com/Faaalllengl/ABNSolutionWeb.git` для fetch/push. OLD не изменялся; файл `.env` не читался.
- NEW до этапа: каталог существовал и был пуст, Git и remote отсутствовали. Созданы локальный Git-репозиторий на ветке `migration`, обязательный `.gitignore` и этот отчёт. Remote NEW не добавлялся.

## OLD: структура и ключевые файлы

В корне присутствуют Python backend (`server.py`), модули `api/`, `services/`, Python-тесты `tests/`, фронтенд HTML/JS/CSS, SQLite в `data/`, генератор документов `DockGeneratorModule/`, шаблоны DOCX/XLSX, справочник переводов и каталог обновлений базы. Также присутствуют пользовательские документы и базы; их содержимое не анализировалось и в NEW не переносилось.

| Файл | Размер, байт | Назначение по расположению/имени |
|---|---:|---|
| `server.py` | 89 418 | HTTP API, серверная логика |
| `services/order_service.py`, `services/part_service.py`, `services/validation.py` | не замерялись отдельно | Сервисы заказов/позиций и валидация |
| `index.html`, `base.html`, `order.html`, `identification-acts.html` | 5 351; 4 634; 12 050; 5 701 | Страницы приложения |
| `app.js`, `base.js`, `order.js`, `identification-acts.js`, `navigation.js` | 8 307; 6 788; 25 293; 8 489; 1 713 | Клиентские сценарии и навигация |
| `styles.css` | 31 631 | Стили интерфейса |
| `schema.sql` | 5 399 | Схема SQLite |
| `requirements.txt` | 55 | Python-зависимости |
| `data/abn_solution.db` | 335 872 | Рабочая база OLD; не открывалась |
| `DockGeneratorModule/contract_template.docx` | 60 217 | Шаблон контракта |
| `DockGeneratorModule/invoice_template.xlsx` | 20 142 | Шаблон инвойса |
| `DockGeneratorModule/packing_list_template.xlsx` | 10 792 | Шаблон упаковочного листа |

Наличие пользовательских XLSX/DOCX/PDF обнаружено в каталогах заказов и `IdentificationActs`; содержимое не проверялось. Эти файлы могут содержать персональные или коммерческие данные, поэтому не включаются в фикстуры без отдельного решения и обезличивания.

## Окружение

- Node.js `v24.19.0`; npm `12.2.1`.
- Rust `rustc 1.100.0`; Cargo `1.100.0`.
- Python `3.12.9`; `openpyxl 3.1.5`, `pdfplumber 0.11.10`, `python-docx 1.2.0`.
- Tauri CLI не найден; локальный `node_modules/.bin/tauri.cmd` также отсутствует. Ничего глобально не устанавливалось.
- В каталоге WebView2 обнаружена версия `158.0.4370.45`.
- Свободно на диске C: `84 030 889 984` байта (~78,3 GiB).

## Быстрая проверка OLD

Запущено `python -m unittest discover -s tests -v` из OLD с `PYTHONDONTWRITEBYTECODE=1`. Результат: **33 теста пройдены**, `OK`, 8,581 с. Тесты используют временную/in-memory базу; целевая база не открывалась. OLD после запуска остался без изменений.

## Итог и продолжение

Разведка завершена. Этап 1 (аудит) ещё не начинался. На следующем этапе изучить исходники OLD и подготовить `docs/MIGRATION_AUDIT.md`; отдельно рассмотреть матрицу библиотек, схему БД, Gemini и меры защиты из эталона.
