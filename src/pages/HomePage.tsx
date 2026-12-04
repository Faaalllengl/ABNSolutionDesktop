import { useEffect, useMemo, useState, type FormEvent } from 'react';
import type { Client, OrderSummary } from '../types/models';
import { ordersApi } from '../services/orders';
import { settingsApi } from '../services/settings';
import { chooseFile } from '../services/files';
import { notify } from '../utils/toast';
import { AppShell } from '../components/AppShell';
import { PageMessage } from '../components/PageMessage';

interface DashboardTask { id: string; title: string; done: boolean }
const TASKS_KEY = 'abn-dashboard-tasks';

function readTasks(): DashboardTask[] {
  try {
    const value: unknown = JSON.parse(localStorage.getItem(TASKS_KEY) ?? '[]');
    return Array.isArray(value) ? value as DashboardTask[] : [];
  } catch { return []; }
}

export function HomePage() {
  const [orders, setOrders] = useState<OrderSummary[]>([]);
  const [clients, setClients] = useState<Client[]>([]);
  const [tasks, setTasks] = useState(readTasks);
  const [query, setQuery] = useState('');
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [importOpen, setImportOpen] = useState(false);
  const [filePath, setFilePath] = useState('');
  const [fileName, setFileName] = useState('Выберите файл или перетащите его сюда');
  const [saving, setSaving] = useState(false);
  const [taskFormOpen, setTaskFormOpen] = useState(false);
  const [databaseBusy, setDatabaseBusy] = useState(false);

  useEffect(() => {
    let active = true;
    Promise.all([ordersApi.list(), ordersApi.clients()])
      .then(([orderRows, clientRows]) => { if (active) { setOrders(orderRows); setClients(clientRows); } })
      .catch((reason: Error) => { if (active) setError(reason.message); })
      .finally(() => { if (active) setLoading(false); });
    return () => { active = false; };
  }, []);

  useEffect(() => { localStorage.setItem(TASKS_KEY, JSON.stringify(tasks)); }, [tasks]);

  const filteredOrders = useMemo(() => {
    const normalized = query.trim().toLocaleLowerCase('ru');
    if (!normalized) return orders;
    return orders.filter((order) => `${order.orderNumber} ${order.name} ${order.totalPriceUsd}`.toLocaleLowerCase('ru').includes(normalized));
  }, [orders, query]);

  const pickPdf = async () => {
    try {
      const path = await chooseFile(['pdf'], 'PDF-файл производителя');
      if (path) { setFilePath(path); setFileName(path.split(/[\\/]/).pop() ?? path); }
    } catch (reason) { notify((reason as Error).message); }
  };

  const importLegacyDatabase = async () => {
    try {
      const path = await chooseFile(['db', 'sqlite', 'sqlite3'], 'База данных ABN Solution');
      if (!path || !window.confirm('Импортировать выбранную базу? Текущая база приложения будет сохранена в резервную копию; исходный файл не изменяется.')) return;
      setDatabaseBusy(true);
      const result = await settingsApi.importLegacyDatabase(path);
      const [orderRows, clientRows] = await Promise.all([ordersApi.list(), ordersApi.clients()]);
      setOrders(orderRows);
      setClients(clientRows);
      notify(`Импортировано: заказов ${result.orders}, деталей ${result.parts}, клиентов ${result.clients}`);
    } catch (reason) { notify((reason as Error).message); }
    finally { setDatabaseBusy(false); }
  };

  const importOrder = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (!filePath) { notify('Выберите PDF-файл производителя'); return; }
    const form = new FormData(event.currentTarget);
    setSaving(true);
    try {
      const result = await ordersApi.importPdf({
        filePath,
        name: String(form.get('order_name') ?? ''),
        orderNumber: String(form.get('order_number') ?? ''),
        clientId: Number(form.get('client_id')),
        contractNumber: String(form.get('contract_number') ?? ''),
        contractDate: String(form.get('contract_date') ?? ''),
        deliveryCity: String(form.get('delivery_city') ?? ''),
        packing: String(form.get('packing') ?? ''),
      });
      notify(`Заказ создан: ${result.order.name}`);
      window.location.href = `/?page=order&id=${result.order.orderId}`;
    } catch (reason) { notify((reason as Error).message); }
    finally { setSaving(false); }
  };

  const deleteOrder = async (order: OrderSummary) => {
    if (!window.confirm(`Удалить заказ «${order.name}» вместе с папкой?`)) return;
    try {
      await ordersApi.delete(order.orderId);
      setOrders((values) => values.filter((value) => value.orderId !== order.orderId));
      notify('Заказ удалён');
    } catch (reason) { notify((reason as Error).message); }
  };

  const createTask = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    const title = String(form.get('title') ?? '').trim();
    if (!title) return;
    setTasks((values) => [...values, { id: crypto.randomUUID(), title, done: false }]);
    event.currentTarget.reset();
    setTaskFormOpen(false);
  };

  return (
    <AppShell screen="home" title="Главная" eyebrow="ABN SOLUTION / ОБЗОР"
      actions={<label className="search-box" htmlFor="orderSearch"><span aria-hidden="true">⌕</span><input id="orderSearch" type="search" placeholder="Поиск по заказам" value={query} onChange={(event) => setQuery(event.target.value)} /></label>}>
      <section className="dashboard-grid">
        <article className="panel orders-panel" id="orders">
          <div className="panel-heading"><div><p className="eyebrow">АКТИВНОСТЬ</p><h2>Последние заказы</h2></div><div className="panel-heading-actions">{!loading && !error && orders.length === 0 && clients.length === 0 ? <button className="text-button" disabled={databaseBusy} onClick={() => void importLegacyDatabase()}>{databaseBusy ? 'Импортирую базу…' : 'Перенести старую базу'}</button> : null}<button className="outline-button" onClick={() => setImportOpen(true)}>Добавить заказ <span aria-hidden="true">＋</span></button></div></div>
          {error ? <PageMessage error={error} /> : <div className="table-wrap"><table><thead><tr><th>ЗАКАЗ</th><th>ПОСТАВЩИК</th><th>ДАТА ДОБАВЛЕНИЯ</th><th>СУММА</th><th></th><th></th></tr></thead>
            <tbody>{loading ? <tr><td className="table-loading-row" colSpan={6}>Загрузка заказов…</td></tr> : filteredOrders.map((order) => <tr key={order.orderId} data-search={`${order.orderNumber} ${order.name} ${order.totalPriceUsd}`}>
              <td className="order-cell"><a className="order-number order-link" href={`/?page=order&id=${order.orderId}`}>№ {order.orderNumber}</a><span className="order-name">{order.name}</span></td>
              <td className="supplier-name">{order.supplierName}</td><td>{new Date(order.addedAt).toLocaleDateString('ru-RU')}</td>
              <td className="money">${order.totalPriceUsd.toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}</td>
              <td><a className="row-arrow" href={`/?page=order&id=${order.orderId}`} aria-label={`Открыть заказ ${order.orderNumber}`}>›</a></td>
              <td><button className="order-delete" onClick={() => void deleteOrder(order)} aria-label={`Удалить заказ ${order.orderNumber}`}>×</button></td>
            </tr>)}{!loading && !error && filteredOrders.length === 0 ? <tr><td className="empty-state" colSpan={6}>{orders.length ? 'Заказы не найдены' : 'Заказов пока нет'}</td></tr> : null}</tbody>
          </table></div>}
        </article>
        <div className="side-panels"><article className="panel tasks-panel">
          <div className="panel-heading"><div><p className="eyebrow">ЗАДАЧИ</p><h2>Задачи</h2></div><button className="plus-button" type="button" title="Добавить задачу" aria-label="Добавить задачу" onClick={() => setTaskFormOpen((value) => !value)}>+</button></div>
          {taskFormOpen ? <form className="task-form" onSubmit={createTask}><input name="title" type="text" maxLength={160} placeholder="Новая задача" aria-label="Новая задача" autoFocus /><button className="task-submit">Добавить</button></form> : null}
          <div className="task-list">{tasks.map((task) => <div className="task-item" key={task.id} data-task-id={task.id}>
            <label className="task-toggle"><input type="checkbox" checked={task.done} onChange={(event) => setTasks((values) => values.map((value) => value.id === task.id ? { ...value, done: event.target.checked } : value))} /><span className="checkmark" /><span className="task-title">{task.title}</span></label>
            <button className="task-delete" type="button" title="Удалить задачу" aria-label={`Удалить задачу: ${task.title}`} onClick={() => setTasks((values) => values.filter((value) => value.id !== task.id))}>×</button>
          </div>)}{tasks.length === 0 ? <p className="task-empty">Задач пока нет</p> : null}</div>
        </article></div>
      </section>

      <div className={`modal${importOpen ? ' show' : ''}`} aria-hidden={!importOpen} onMouseDown={(event) => { if (event.target === event.currentTarget) setImportOpen(false); }}>
        <div className="modal-card" role="dialog" aria-modal="true" aria-labelledby="importTitle">
          <button className="modal-close" onClick={() => setImportOpen(false)} aria-label="Закрыть">×</button><p className="eyebrow">GREAT PLAINS / НОВЫЙ ЗАКАЗ</p><h2 id="importTitle">Добавить заказ</h2>
          <p className="modal-caption">Загрузите PDF-прайс производителя и укажите данные контракта для будущих документов.</p>
          <form onSubmit={importOrder}>
            <label>Название заказа<input name="order_name" placeholder="Например, Запчасти для сеялки" /></label>
            <label>Номер заказа <span className="optional">необязательно</span><input name="order_number" placeholder="Будет создан автоматически" /></label>
            <label>Импортёр и получатель<select name="client_id" required defaultValue=""><option value="" disabled>Выберите клиента</option>{clients.map((client) => <option value={client.clientId} key={client.clientId}>{client.nameRu}</option>)}</select></label>
            <div className="form-grid"><label>Номер контракта<input name="contract_number" placeholder="01326" required /></label><label>Дата контракта<input name="contract_date" type="date" required /></label></div>
            <div className="form-grid"><label>Город доставки<input name="delivery_city" defaultValue="Уральск" required /></label><label>Упаковка<input name="packing" defaultValue="Коробка" required /></label></div>
            <div className="file-drop"><span>PDF-файл производителя</span><span>{fileName}</span><button className="file-drop-button" type="button" onClick={() => void pickPdf()}>Выбрать PDF</button></div>
            <div className="modal-actions"><button type="button" className="text-button" onClick={() => setImportOpen(false)}>Отмена</button><button className="primary-button" disabled={saving}>{saving ? 'Создаём…' : 'Создать заказ'}</button></div>
          </form>
        </div>
      </div>
    </AppShell>
  );
}
