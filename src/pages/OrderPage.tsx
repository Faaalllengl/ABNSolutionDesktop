import { useEffect, useMemo, useRef, useState, type FormEvent } from 'react';
import type { Client, Order, OrderItem, Screen } from '../types/models';
import { ordersApi } from '../services/orders';
import { settingsApi } from '../services/settings';
import { chooseFile } from '../services/files';
import { notify } from '../utils/toast';
import { AppShell } from '../components/AppShell';
import { PageMessage } from '../components/PageMessage';
import { TnvedImportDialog } from '../components/TnvedImportDialog';

const columns = [
  ['rowNumber', '№'], ['russianName', 'Русское название'], ['productName', 'Английское название'], ['article', 'Артикул'],
  ['quantity', 'Количество'], ['unitPriceUsd', 'Цена USD'], ['totalPriceUsd', 'Сумма USD'], ['unitWeightKg', 'Вес, кг'],
  ['tnvedCode', 'ТН ВЭД'], ['identificationActNames', 'Акт идентификации'], ['oktruCode', 'ОКТРУ'],
] as const;
type ColumnKey = typeof columns[number][0];
type CompletenessFilter = 'all' | 'incomplete' | 'complete';
type ActFilter = 'all' | 'has' | 'none';
type IdentificationView = 'choose' | 'manual' | 'file';

const defaultColumns = columns.map(([key]) => key);
const numericColumns = new Set<ColumnKey>(['rowNumber', 'quantity', 'unitPriceUsd', 'totalPriceUsd', 'unitWeightKg']);
const columnStorageKey = 'abn.order.table-columns.v1';
const sharedPartFields = new Set<keyof OrderItem>(['productName', 'russianName', 'unitWeightKg', 'tnvedCode', 'oktruCode']);

function missingNumber(value: number | null | undefined): boolean { return value === null || value === undefined || !Number.isFinite(Number(value)); }
function money(value: number): string { return `$${Number(value || 0).toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`; }
function readColumns(): Set<ColumnKey> {
  try {
    const value: unknown = JSON.parse(localStorage.getItem(columnStorageKey) ?? 'null');
    if (Array.isArray(value)) return new Set(value.filter((key): key is ColumnKey => defaultColumns.includes(key as ColumnKey)));
  } catch { /* Use the default visible columns when storage is unavailable. */ }
  return new Set(defaultColumns);
}

export function OrderPage({ orderId }: { orderId: number | null }) {
  const [order, setOrder] = useState<Order | null>(null);
  const [clients, setClients] = useState<Client[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [saving, setSaving] = useState(false);
  const [saveState, setSaveState] = useState('Изменения ещё не сохранены');
  const [metaOpen, setMetaOpen] = useState(false);
  const [dirty, setDirty] = useState(false);
  const [query, setQuery] = useState('');
  const [completeness, setCompleteness] = useState<CompletenessFilter>('all');
  const [actFilter, setActFilter] = useState<ActFilter>('all');
  const [visibleColumns, setVisibleColumns] = useState(readColumns);
  const [sort, setSort] = useState<{ key: ColumnKey | ''; direction: 1 | -1 }>({ key: '', direction: 1 });
  const [translateBusy, setTranslateBusy] = useState(false);
  const [geminiSecret, setGeminiSecret] = useState('');
  const translationDialog = useRef<HTMLDialogElement>(null);
  const [generateBusy, setGenerateBusy] = useState(false);
  const [generationNote, setGenerationNote] = useState('');
  const [identificationView, setIdentificationView] = useState<IdentificationView>('choose');
  const [identificationSearch, setIdentificationSearch] = useState('');
  const [selection, setSelection] = useState<Set<number>>(new Set());
  const [identificationBusy, setIdentificationBusy] = useState(false);
  const [identificationStatus, setIdentificationStatus] = useState('');
  const [newTask, setNewTask] = useState('');
  const [tnvedImportOpen, setTnvedImportOpen] = useState(false);
  const identificationDialog = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    let active = true;
    if (!orderId) { setError('Не указан заказ'); setLoading(false); return; }
    Promise.all([ordersApi.get(orderId), ordersApi.clients()])
      .then(([loadedOrder, loadedClients]) => { if (active) { setOrder(loadedOrder); setClients(loadedClients); setError(''); setSaveState('Изменения ещё не сохранены'); } })
      .catch((reason: Error) => { if (active) setError(reason.message); })
      .finally(() => { if (active) setLoading(false); });
    return () => { active = false; };
  }, [orderId]);

  const filteredItems = useMemo(() => {
    if (!order) return [];
    const normalized = query.trim().toLocaleLowerCase('ru');
    const filtered = order.items.filter((item) => {
      const incomplete = !item.russianName || missingNumber(item.unitWeightKg) || !item.tnvedCode;
      const hasAct = Boolean(item.identificationActNames.trim());
      if (completeness === 'incomplete' && !incomplete) return false;
      if (completeness === 'complete' && incomplete) return false;
      if (actFilter === 'has' && !hasAct) return false;
      if (actFilter === 'none' && hasAct) return false;
      const searchValues = [item.russianName, item.productName, item.article, item.tnvedCode, item.identificationActNames, item.oktruCode];
      return !normalized || searchValues.some((value) => String(value ?? '').toLocaleLowerCase('ru').includes(normalized));
    });
    if (!sort.key) return filtered;
    return filtered.slice().sort((left, right) => {
      if (sort.key === 'rowNumber') return (left.lineNumber - right.lineNumber) * sort.direction;
      const a = left[sort.key as keyof OrderItem] ?? '';
      const b = right[sort.key as keyof OrderItem] ?? '';
      const comparison = numericColumns.has(sort.key as ColumnKey)
        ? Number(a || 0) - Number(b || 0)
        : String(a).localeCompare(String(b), 'ru', { numeric: true, sensitivity: 'base' });
      return comparison * sort.direction;
    });
  }, [order, query, completeness, actFilter, sort]);

  const setOrderField = <K extends keyof Order>(key: K, value: Order[K]) => {
    setOrder((current) => current ? { ...current, [key]: value } : current);
    setDirty(true);
    setSaveState('Есть несохранённые изменения');
  };

  const updateItem = (itemId: number, key: keyof OrderItem, raw: string) => {
    setOrder((current) => {
      if (!current) return current;
      const target = current.items.find((item) => item.orderItemId === itemId);
      if (!target) return current;
      const numeric = key === 'quantity' || key === 'unitPriceUsd' || key === 'unitWeightKg';
      const value: unknown = numeric ? (raw === '' ? null : Number(raw)) : raw;
      const items = current.items.map((item) => {
        const samePart = target.partId != null && item.partId === target.partId;
        if (item.orderItemId !== itemId && !(samePart && sharedPartFields.has(key))) return item;
        return { ...item, [key]: value };
      });
      return { ...current, items };
    });
    setDirty(true);
    setSaveState('Есть несохранённые изменения');
  };

  const save = async (): Promise<boolean> => {
    if (!order) return false;
    setSaving(true);
    const update = { ...order, contractNumber: order.contractNumber.trim(), deliveryCity: order.deliveryCity.trim() || 'Уральск', packing: order.packing.trim() || 'Коробка' };
    try {
      const saved = await ordersApi.update(update);
      setOrder(saved);
      setDirty(false);
      setSaveState('Изменения заказа и базы сохранены');
      notify('Изменения сохранены в заказе и общей базе');
      return true;
    } catch (reason) {
      notify((reason as Error).message || 'Не удалось сохранить изменения. Проверьте соединение и попробуйте снова.');
      return false;
    } finally { setSaving(false); }
  };

  const openTnvedImport = async () => {
    if (dirty && !(await save())) return;
    setTnvedImportOpen(true);
  };

  const removeItem = async (item: OrderItem) => {
    if (!order || !window.confirm(`Удалить «${item.russianName || item.productName || item.article}» из этого заказа? Запись запчасти в общей базе останется.`)) return;
    try {
      await ordersApi.deleteItem(order.orderId, item.orderItemId);
      setOrder((current) => current ? { ...current, items: current.items.filter((value) => value.orderItemId !== item.orderItemId) } : current);
      setSaveState(dirty ? 'Есть несохранённые изменения' : 'Состав заказа сохранён');
      notify('Запчасть удалена из заказа');
    } catch (reason) { notify((reason as Error).message); }
  };

  const translate = async () => {
    if (!order) return;
    try {
      const settings = await settingsApi.translation();
      if (!settings.configured) {
        translationDialog.current?.showModal();
        return;
      }
    } catch (reason) { notify((reason as Error).message); return; }
    setTranslateBusy(true);
    try {
      const result = await ordersApi.translate(order.orderId);
      setOrder((current) => current ? { ...current, items: result.items } : current);
      const message = result.message || (result.translated ? `Переведено позиций: ${result.translated}` : 'Новых позиций для перевода нет');
      notify(`${message}${result.failed ? ` Не удалось перевести: ${result.failed}.` : ''}${result.timedOut ? ' Сработал общий лимит времени; готовые переводы сохранены.' : ''}`);
    } catch (reason) { notify((reason as Error).message); }
    finally { setTranslateBusy(false); }
  };

  const saveGeminiSecret = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (!geminiSecret.trim()) { notify('Введите ключ Gemini'); return; }
    try {
      await settingsApi.saveTranslationSecret(geminiSecret);
      setGeminiSecret('');
      translationDialog.current?.close();
      await translate();
    } catch (reason) { notify((reason as Error).message); }
  };

  const generateDocuments = async () => {
    if (!order) return;
    if (dirty && !(await save())) return;
    setGenerateBusy(true);
    try {
      const result = await ordersApi.generateDocuments(order.orderId);
      setGenerationNote(result.warnings.join(' '));
      notify(`Создано документов: ${result.files.length}`);
      const refreshed = await ordersApi.get(order.orderId);
      setOrder(refreshed);
    } catch (reason) { notify((reason as Error).message); }
    finally { setGenerateBusy(false); }
  };

  const attachDocument = async (type: 'contract_signed' | 'gtd' | 'permit') => {
    if (!order) return;
    try {
      const path = await chooseFile(['pdf', 'doc', 'docx', 'xls', 'xlsx', 'jpg', 'jpeg', 'png'], 'Документ заказа');
      if (!path) return;
      await ordersApi.addDocument(order.orderId, type, path);
      setOrder(await ordersApi.get(order.orderId));
      notify(`Файл прикреплён: ${path.split(/[\\/]/).pop() ?? path}`);
    } catch (reason) { notify((reason as Error).message); }
  };

  const deleteTask = (index: number) => setOrderField('tasks', order?.tasks.filter((_, taskIndex) => taskIndex !== index) ?? []);
  const submitTask = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const title = newTask.trim();
    if (!title || !order) return;
    setOrderField('tasks', [...order.tasks, { title, isCompleted: false }]);
    setNewTask('');
  };

  const openIdentification = () => {
    setIdentificationView('choose');
    setIdentificationSearch('');
    setIdentificationStatus('');
    window.setTimeout(() => identificationDialog.current?.showModal(), 0);
  };
  const closeIdentification = () => { identificationDialog.current?.close(); };
  const setIdentificationMode = (view: IdentificationView) => {
    setIdentificationView(view);
    if (view === 'manual' && order) setSelection(new Set(order.items.filter((item) => item.requiresIdentificationAct).map((item) => item.orderItemId)));
    if (view === 'file') setIdentificationStatus('');
  };
  const applySelection = async () => {
    if (!order) return;
    setIdentificationBusy(true);
    try {
      const result = await ordersApi.setIdentificationTargets(order.orderId, [...selection]);
      setOrder(await ordersApi.get(order.orderId));
      closeIdentification();
      notify(`Отмечено позиций: ${result.selected}`);
    } catch (reason) { notify((reason as Error).message); }
    finally { setIdentificationBusy(false); }
  };
  const importIdentification = async () => {
    if (!order) return;
    setIdentificationBusy(true);
    setIdentificationStatus('Сверяю артикулы…');
    try {
      const path = await chooseFile(['xlsx'], 'Excel-файл с артикулами');
      if (!path) { setIdentificationStatus(''); return; }
      const result = await ordersApi.importIdentificationTargets(order.orderId, path);
      setOrder(await ordersApi.get(order.orderId));
      setIdentificationStatus(`Импорт завершён. Совпавших и добавленных строк: ${result.attached + result.updated}. Пропущено: ${result.skipped}.`);
      notify('Отметки акта обновлены');
      closeIdentification();
    } catch (reason) { setIdentificationStatus((reason as Error).message); }
    finally { setIdentificationBusy(false); }
  };

  const missingDocuments = order ? [
    !order.documents.some((doc) => doc.documentType === 'contract_original' || doc.documentType === 'contract_signed'),
    !order.documents.some((doc) => doc.documentType === 'invoice'),
    !order.documents.some((doc) => doc.documentType === 'packing'),
    !order.documents.some((doc) => doc.documentType === 'gtd'),
  ].filter(Boolean).length : 4;
  const missingItems = order?.items.filter((item) => !item.russianName || missingNumber(item.unitWeightKg) || !item.tnvedCode).length ?? 0;
  const title = order?.name ?? (loading ? 'Загрузка заказа…' : 'Заказ');

  return <AppShell screen={'order' as Screen} title={title} eyebrow="GREAT PLAINS / ЗАКАЗ"
    actions={<><button className="outline-button" onClick={() => setMetaOpen((value) => !value)} aria-expanded={metaOpen}>Редактировать</button><a className="outline-button" href="/?page=home">← К заказам</a><button className="primary-button" onClick={() => void save()} disabled={saving}>{saving ? 'Сохраняем…' : 'Сохранить'}</button></>}
    footer={saveState}>
    {error ? <PageMessage error={error} /> : loading || !order ? <PageMessage loading={loading} /> : <>
      <div className="breadcrumbs"><a href="/?page=home">Главная</a><span>›</span><a href="/?page=home">Great Plains</a><span>›</span><b>{order.name}</b></div>
      <section className="order-meta panel" hidden={!metaOpen}>
        <div className="meta-field"><span>Номер заказа</span><b>#{order.orderNumber}</b></div>
        <label className="meta-field">Название<input value={order.name} onChange={(event) => setOrderField('name', event.target.value)} /></label>
        <label className="meta-field">Дата заказа<input type="date" value={order.orderDate ?? ''} onChange={(event) => setOrderField('orderDate', event.target.value || null)} /></label>
        <label className="meta-field">Импортёр и получатель<select value={order.clientId ?? ''} onChange={(event) => setOrderField('clientId', event.target.value ? Number(event.target.value) : null)}><option value="">Не выбран</option>{clients.map((client) => <option value={client.clientId} key={client.clientId}>{client.nameRu} / {client.nameEn}</option>)}</select></label>
        <label className="meta-field">Номер контракта<input value={order.contractNumber} onChange={(event) => setOrderField('contractNumber', event.target.value)} /></label>
        <label className="meta-field">Дата контракта<input type="date" value={order.contractDate} onChange={(event) => setOrderField('contractDate', event.target.value)} /></label>
        <label className="meta-field">Город доставки<input value={order.deliveryCity} onChange={(event) => setOrderField('deliveryCity', event.target.value)} /></label>
        <label className="meta-field">Упаковка<input value={order.packing} onChange={(event) => setOrderField('packing', event.target.value)} /></label>
      </section>

      <section className="order-workspace">
        <div className="order-overview panel"><section className="order-documents-summary" aria-labelledby="documentsHeading">
          <div className="order-documents-heading"><h3 id="documentsHeading">Документы</h3><strong className={missingDocuments === 0 ? 'is-complete' : ''}>{missingDocuments ? `Не хватает ${missingDocuments}` : 'Комплект собран'}</strong></div>
          <div className="doc-status-list" aria-label="Состояние документов">{[['contract', 'Контракт'], ['invoice', 'Инвойс'], ['packing', 'Упаковочный лист'], ['gtd', 'ГТД']].map(([type, label]) => {
            const ready = type === 'contract' ? order.documents.some((doc) => doc.documentType === 'contract_original' || doc.documentType === 'contract_signed') : order.documents.some((doc) => doc.documentType === type);
            return <div className="doc-status" key={type}><span className={`doc-dot${ready ? ' ok' : ''}`}>{ready ? '✓' : '!'}</span><span>{label}</span><small>{ready ? 'Прикреплён' : 'Не прикреплён'}</small></div>;
          })}</div>
        </section></div>

        <div className="order-actionbar" aria-label="Действия по заказу">
          <button className="outline-button" onClick={() => { setNewTask(''); document.getElementById('new-order-task')?.focus(); }}>＋ Задача</button>
          <button className="outline-button" onClick={openIdentification}>На акт идентификации</button>
          <button className="outline-button" onClick={() => void openTnvedImport}>Дополнить коды ТН ВЭД</button>
          <details className="order-action-menu"><summary className="outline-button">Документы <span className="disclosure-chevron" aria-hidden="true" /></summary><div className="order-action-menu-panel">
            <button className="tool-button" onClick={() => void generateDocuments()} disabled={generateBusy}><span>{generateBusy ? 'Генерируем…' : 'Сгенерировать документы'}</span></button>
            <p className="empty-note">{generationNote}</p>
            <button className="tool-button" onClick={() => void attachDocument('contract_signed')}>Прикрепить подписанный контракт</button>
            <button className="tool-button" onClick={() => void attachDocument('gtd')}>Прикрепить ГТД</button>
            <button className="tool-button" onClick={() => void attachDocument('permit')}>Добавить разрешительный документ</button>
          </div></details>
          <button className="outline-button" onClick={() => void translate()} disabled={translateBusy}>{translateBusy ? 'Переводим…' : 'Перевести позиции'}</button>
          <button className="outline-button" onClick={() => notify(`Папка заказа: ${order.folderPath || 'не указана'}`)}>Папка заказа</button>
        </div>

        <article className="panel order-items-panel">
          <div className="panel-heading"><div><p className="eyebrow">СОСТАВ ЗАКАЗА</p><h2>Позиции <span className="sub-count">{filteredItems.length === order.items.length ? `${order.items.length} позиций` : `${filteredItems.length} из ${order.items.length} позиций`}</span></h2></div>{missingItems ? <span className="attention-hint">Есть поля для заполнения</span> : null}</div>
          <div className="order-table-tools" aria-label="Поиск, фильтры и настройки таблицы">
            <label className="table-search"><span className="visually-hidden">Поиск по позициям</span><input type="search" placeholder="Поиск по названию, артикулу, коду…" value={query} onChange={(event) => setQuery(event.target.value)} /></label>
            <label className="table-filter"><span>Заполнение</span><select value={completeness} onChange={(event) => setCompleteness(event.target.value as CompletenessFilter)}><option value="all">Все позиции</option><option value="incomplete">Есть пропуски</option><option value="complete">Заполнены</option></select></label>
            <label className="table-filter"><span>Акт</span><select value={actFilter} onChange={(event) => setActFilter(event.target.value as ActFilter)}><option value="all">Все</option><option value="has">С актом</option><option value="none">Без акта</option></select></label>
            <details className="column-settings"><summary className="outline-button">Столбцы <span className="disclosure-chevron" aria-hidden="true" /></summary><div className="column-settings-panel" aria-label="Видимые столбцы">{columns.map(([key, label]) => <label key={key}><input type="checkbox" checked={visibleColumns.has(key)} disabled={visibleColumns.size === 1 && visibleColumns.has(key)} onChange={(event) => setVisibleColumns((current) => {
              const next = new Set(current);
              if (event.target.checked) next.add(key); else next.delete(key);
              localStorage.setItem(columnStorageKey, JSON.stringify([...next]));
              return next;
            })} /><span>{label}</span></label>)}</div></details>
            <button className="table-reset outline-button" onClick={() => { setQuery(''); setCompleteness('all'); setActFilter('all'); setSort({ key: '', direction: 1 }); setVisibleColumns(new Set(defaultColumns)); localStorage.removeItem(columnStorageKey); }}>Сбросить</button>
          </div>
          <div className="table-wrap order-table-wrap"><table className="items-table"><thead><tr>{columns.map(([key, label]) => <th data-column={key} key={key} aria-sort={sort.key === key ? (sort.direction === 1 ? 'ascending' : 'descending') : 'none'}><button className="table-sort" data-direction={sort.key === key ? (sort.direction === 1 ? '▲' : '▼') : ''} onClick={() => setSort((current) => ({ key, direction: current.key === key ? (current.direction === 1 ? -1 : 1) : 1 }))}>{label}</button></th>)}<th>Действия</th></tr></thead>
            <tbody>{filteredItems.map((item, index) => {
              const targetClass = item.requiresIdentificationAct ? (item.identificationActNames ? 'identification-target-complete' : 'identification-target-missing') : '';
              return <tr className={targetClass} key={item.orderItemId}>
                <td data-column="rowNumber">{index + 1}</td>
                <td data-column="russianName"><input className="cell-input" value={item.russianName ?? ''} placeholder="Заполнить" onChange={(event) => updateItem(item.orderItemId, 'russianName', event.target.value)} /></td>
                <td data-column="productName"><input className="cell-input" value={item.productName} onChange={(event) => updateItem(item.orderItemId, 'productName', event.target.value)} /></td><td data-column="article" className="article">{item.article}</td>
                <td data-column="quantity"><input className="cell-input number" type="number" min="0" step="any" value={item.quantity} onChange={(event) => updateItem(item.orderItemId, 'quantity', event.target.value)} /></td>
                <td data-column="unitPriceUsd"><input className="cell-input number" type="number" min="0" step="0.01" value={item.unitPriceUsd} onChange={(event) => updateItem(item.orderItemId, 'unitPriceUsd', event.target.value)} /></td>
                <td data-column="totalPriceUsd" className="line-total">{money(item.totalPriceUsd)}</td>
                <td data-column="unitWeightKg"><input className="cell-input number" type="number" min="0" step="0.001" value={item.unitWeightKg ?? ''} placeholder="—" onChange={(event) => updateItem(item.orderItemId, 'unitWeightKg', event.target.value)} /></td>
                <td data-column="tnvedCode"><input className="cell-input" value={item.tnvedCode ?? ''} placeholder="Заполнить" onChange={(event) => updateItem(item.orderItemId, 'tnvedCode', event.target.value)} /></td>
                <td data-column="identificationActNames" className="act-name-cell">{item.identificationActNames || <span className="muted">—</span>}</td>
                <td data-column="oktruCode"><input className="cell-input" value={item.oktruCode ?? ''} placeholder="—" onChange={(event) => updateItem(item.orderItemId, 'oktruCode', event.target.value)} /></td>
                <td><button className="order-delete order-item-delete" onClick={() => void removeItem(item)} aria-label={`Удалить ${item.russianName || item.productName || item.article} из этого заказа`} title="Удалить из заказа">×</button></td>
              </tr>;
            })}{filteredItems.length === 0 ? <tr><td className="table-empty" colSpan={12}>По заданным условиям позиции не найдены</td></tr> : null}</tbody>
          </table></div>
        </article>

        <details className="order-tasks-panel"><summary>Задачи <span className="sub-count">{order.tasks.length}</span></summary>
          <form className="task-form" onSubmit={submitTask}><input id="new-order-task" value={newTask} maxLength={160} placeholder="Новая задача" onChange={(event) => setNewTask(event.target.value)} /><button className="task-submit">Добавить</button></form>
          <div className="task-list">{order.tasks.map((task, index) => <div className="task-item" key={task.taskId ?? `${task.title}-${index}`}>
            <label className="task-toggle"><input type="checkbox" checked={task.isCompleted} onChange={(event) => setOrderField('tasks', order.tasks.map((value, i) => i === index ? { ...value, isCompleted: event.target.checked } : value))} /><span className="checkmark" /><span className="task-title">{task.title}</span></label>
            <button type="button" className="task-delete" aria-label={`Удалить задачу: ${task.title}`} onClick={() => deleteTask(index)}>×</button>
          </div>)}{order.tasks.length === 0 ? <p className="empty-note">Задач пока нет</p> : null}</div>
        </details>
      </section>

      {tnvedImportOpen ? <TnvedImportDialog onClose={() => setTnvedImportOpen(false)} onApplied={async () => setOrder(await ordersApi.get(order.orderId))} /> : null}
      <dialog className="identification-dialog" ref={identificationDialog} onClick={(event) => { if (event.target === event.currentTarget) closeIdentification(); }}>
        <div className="identification-dialog-card"><header className="identification-dialog-header"><div><h2>Позиции для акта идентификации</h2><p>Отмеченные запчасти сохраняются в общей базе и будут отмечаться в других заказах. Красный цвет — акта ещё нет, зелёный — он прикреплён.</p></div><button className="modal-close" onClick={closeIdentification} aria-label="Закрыть">×</button></header>
          {identificationView === 'choose' ? <section className="identification-view"><div className="identification-mode-list">
            <button className="identification-mode" onClick={() => setIdentificationMode('manual')}><strong>Указать вручную</strong><span>Выбрать нужные позиции заказа кликом по строкам</span><b aria-hidden="true">›</b></button>
            <button className="identification-mode" onClick={() => setIdentificationMode('file')}><strong>Загрузить из файла</strong><span>Сверить артикулы из колонки A файла Excel</span><b aria-hidden="true">›</b></button>
          </div></section> : null}
          {identificationView === 'manual' ? <section className="identification-view">
            <label className="identification-search"><span className="visually-hidden">Поиск позиций</span><input type="search" placeholder="Поиск по названию или артикулу" value={identificationSearch} onChange={(event) => setIdentificationSearch(event.target.value)} /></label>
            <div className="identification-item-list" role="group" aria-label="Позиции заказа">{order.items.filter((item) => !identificationSearch || `${item.article} ${item.russianName} ${item.productName}`.toLocaleLowerCase('ru').includes(identificationSearch.toLocaleLowerCase('ru'))).map((item) => {
              const locked = item.requiresIdentificationAct;
              const selected = locked || selection.has(item.orderItemId);
              const actName = item.identificationActNames.trim();
              return <button key={item.orderItemId} className={`identification-choice${selected ? ' is-selected' : ''}`} disabled={locked} aria-pressed={selected} onClick={() => setSelection((current) => { const next = new Set(current); if (next.has(item.orderItemId)) next.delete(item.orderItemId); else next.add(item.orderItemId); return next; })}>
                <span className="identification-choice-copy"><strong>{item.russianName || item.productName || 'Без названия'}</strong><small>{item.article}</small></span>
                <span className={`identification-choice-act${actName ? ' has-act' : ''}`}>{locked ? 'Уже отмечена в базе' : actName ? `Акт: ${actName}` : 'Акт не прикреплён'}</span>
              </button>;
            })}</div>
            <footer className="identification-dialog-footer"><span>Отмечено: {selection.size}</span><div><button className="outline-button" onClick={() => setIdentificationMode('choose')}>Назад</button><button className="primary-button" disabled={identificationBusy} onClick={() => void applySelection()}>{identificationBusy ? 'Сохраняем…' : 'ОК'}</button></div></footer>
          </section> : null}
          {identificationView === 'file' ? <section className="identification-view">
            <div className="identification-file-box"><strong>Excel-файл (.xlsx)</strong><span>Артикулы должны находиться в колонке A первого листа. Файл используется только для сверки с позициями этого заказа.</span><button className="outline-button" disabled={identificationBusy} onClick={() => void importIdentification()}>{identificationBusy ? 'Сверяю артикулы…' : 'Выбрать Excel-файл'}</button></div>
            <p className="identification-import-status" role="status">{identificationStatus}</p><footer className="identification-dialog-footer"><span>Совпавшие позиции будут отмечены в заказе</span><div><button className="outline-button" onClick={() => setIdentificationMode('choose')}>Назад</button></div></footer>
          </section> : null}
        </div>
      </dialog>
      <dialog className="identification-dialog" ref={translationDialog} onClose={() => setGeminiSecret('')}>
        <form className="identification-dialog-card" onSubmit={(event) => void saveGeminiSecret(event)}>
          <header className="identification-dialog-header"><div><h2>Ключ Gemini</h2><p>Ключ сохраняется в Windows Credential Manager. Он не передаётся в интерфейс после сохранения.</p></div><button type="button" className="modal-close" onClick={() => translationDialog.current?.close()} aria-label="Закрыть">×</button></header>
          <label className="translation-key-field">API-ключ<input className="cell-input" type="password" autoComplete="new-password" value={geminiSecret} onChange={(event) => setGeminiSecret(event.target.value)} /></label>
          <footer className="identification-dialog-footer"><span>Секрет хранится на этом компьютере</span><div><button type="button" className="outline-button" onClick={() => translationDialog.current?.close()}>Отмена</button><button type="submit" className="primary-button">Сохранить и перевести</button></div></footer>
        </form>
      </dialog>
    </>}
  </AppShell>;
}
