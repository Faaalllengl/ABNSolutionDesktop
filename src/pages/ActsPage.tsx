import { useEffect, useState, type FormEvent } from 'react';
import type { IdentificationAct, IdentificationActSummary, Part } from '../types/models';
import { actsApi } from '../services/acts';
import { chooseAnyFile, chooseFile } from '../services/files';
import { notify } from '../utils/toast';
import { AppShell } from '../components/AppShell';
import { PageMessage } from '../components/PageMessage';

const dateLabel = (value: string) => new Date(value.includes('T') ? value : `${value.replace(' ', 'T')}Z`).toLocaleDateString('ru-RU');

export function ActsPage() {
  const [acts, setActs] = useState<IdentificationActSummary[]>([]);
  const [act, setAct] = useState<IdentificationAct | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [createOpen, setCreateOpen] = useState(false);
  const [createBusy, setCreateBusy] = useState(false);
  const [createError, setCreateError] = useState('');
  const [filePath, setFilePath] = useState('');
  const [pickerOpen, setPickerOpen] = useState(false);
  const [query, setQuery] = useState('');
  const [parts, setParts] = useState<Part[]>([]);
  const [searching, setSearching] = useState(false);
  const [importing, setImporting] = useState(false);

  const loadActs = async () => { const rows = await actsApi.list(); setActs(rows); setError(''); };
  const loadAct = async (actId: number) => setAct(await actsApi.get(actId));

  useEffect(() => {
    let active = true;
    actsApi.list().then((rows) => { if (active) setActs(rows); })
      .catch((reason: Error) => { if (active) setError(reason.message); })
      .finally(() => { if (active) setLoading(false); });
    return () => { active = false; };
  }, []);

  useEffect(() => {
    if (!pickerOpen || !query.trim()) { setParts([]); return; }
    let active = true;
    const timer = window.setTimeout(() => {
      setSearching(true);
      actsApi.findParts(query.trim()).then((rows) => { if (active) setParts(rows); })
        .catch((reason: Error) => { if (active) notify(reason.message); })
        .finally(() => { if (active) setSearching(false); });
    }, 180);
    return () => { active = false; window.clearTimeout(timer); };
  }, [pickerOpen, query]);

  const createAct = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const name = filePath.split(/[\\/]/).pop()?.trim();
    if (!name) { setCreateError('Выберите файл акта'); return; }
    setCreateBusy(true); setCreateError('');
    try {
      const created = await actsApi.create(name);
      setCreateOpen(false); setFilePath(''); await loadActs(); await loadAct(created.actId); notify('Акт создан');
    } catch (reason) { setCreateError((reason as Error).message); }
    finally { setCreateBusy(false); }
  };

  const deleteAct = async () => {
    if (!act || !window.confirm('Удалить акт и список прикреплённых к нему запчастей?')) return;
    try { await actsApi.delete(act.actId); setAct(null); await loadActs(); notify('Акт удалён'); }
    catch (reason) { notify((reason as Error).message); }
  };

  const attachPart = async (part: Part) => {
    if (!act) return;
    try { await actsApi.addPart(act.actId, part.partId); await loadAct(act.actId); await loadActs(); setPickerOpen(false); notify('Запчасть прикреплена'); }
    catch (reason) { notify((reason as Error).message); }
  };

  const removePart = async (part: Part) => {
    if (!act) return;
    try { await actsApi.removePart(act.actId, part.partId); await loadAct(act.actId); await loadActs(); notify('Запчасть убрана из акта'); }
    catch (reason) { notify((reason as Error).message); }
  };

  const importParts = async () => {
    if (!act) return;
    setImporting(true);
    try {
      const path = await chooseFile(['xlsx'], 'Excel-файл с деталями для акта');
      if (!path) return;
      const result = await actsApi.import(act.actId, path);
      await loadAct(act.actId); await loadActs();
      notify(`Добавлено: ${result.attached}; создано или обновлено: ${result.inserted + result.updated}${result.skipped ? `; пропущено: ${result.skipped}` : ''}`);
    } catch (reason) { notify((reason as Error).message); }
    finally { setImporting(false); }
  };

  return <AppShell screen="acts" title="Акты идентификации" eyebrow="ABN SOLUTION / ДОКУМЕНТЫ"
    actions={<button className="primary-button" onClick={() => { setFilePath(''); setCreateError(''); setCreateOpen(true); }}>Добавить новый акт <span aria-hidden="true">＋</span></button>}
    footer="Хранение актов и состава в базе данных">
    <div className="breadcrumbs"><a href="/?page=home">Главная</a><span>›</span><b>Акты идентификации</b></div>
    {!act ? <section className="panel identification-panel">
      <div className="panel-heading"><div><p className="eyebrow">РЕЕСТР</p><h3>Сохранённые акты</h3></div><span className="base-count">{acts.length} {acts.length === 1 ? 'акт' : 'актов'}</span></div>
      {error ? <PageMessage error={error} /> : <div className="table-wrap"><table className="acts-table"><thead><tr><th>НАЗВАНИЕ АКТА</th><th>ЗАПЧАСТИ</th><th>ДАТА ДОБАВЛЕНИЯ</th><th /></tr></thead><tbody>
        {loading ? <tr><td className="table-loading-row" colSpan={4}>Загрузка актов…</td></tr> : acts.map((row) => <tr key={row.actId}><td><button className="act-open-link" onClick={() => void loadAct(row.actId)}>{row.name}</button></td><td>{row.partCount} поз.</td><td>{dateLabel(row.createdAt)}</td><td><button className="row-arrow" onClick={() => void loadAct(row.actId)} aria-label={`Открыть акт ${row.name}`}>→</button></td></tr>)}
        {!loading && acts.length === 0 ? <tr><td className="empty-state" colSpan={4}>Актов пока нет. Создайте первый акт кнопкой выше.</td></tr> : null}
      </tbody></table></div>}
    </section> : <section className="panel identification-panel">
      <div className="panel-heading"><div><button className="text-button back-to-acts" onClick={() => { setAct(null); void loadActs(); }}>← Все акты</button><p className="eyebrow">АКТ ИДЕНТИФИКАЦИИ</p><h3>{act.name}</h3></div><button className="outline-button danger-outline" onClick={() => void deleteAct()}>Удалить акт</button></div>
      <div className="act-actions"><button className="outline-button" onClick={() => { setQuery(''); setParts([]); setPickerOpen(true); }}>Добавить запчасть из базы</button><button className="outline-button" disabled={importing} onClick={() => void importParts()}>{importing ? 'Импортируем…' : 'Импортировать из Excel'}</button></div>
      <p className="base-note">Excel: артикул в колонке A, наименование на русском в колонке B; одна запчасть на строку. Если артикул уже есть в базе, к акту прикрепится существующая запись.</p>
      <div className="table-wrap"><table className="acts-table act-parts-table"><thead><tr><th>АРТИКУЛ</th><th>НАИМЕНОВАНИЕ НА РУССКОМ</th><th>ПОСТАВЩИК</th><th /></tr></thead><tbody>
        {act.parts.map((part) => <tr key={part.partId}><td><b className="article-value">{part.article}</b></td><td>{part.russianName || part.originalName || '—'}</td><td>{part.supplierName || part.supplierId}</td><td><button className="text-button remove-act-part" onClick={() => void removePart(part)}>Убрать</button></td></tr>)}
        {act.parts.length === 0 ? <tr><td colSpan={4} className="empty-state">Список пуст. Добавьте запчасть из базы или импортируйте Excel.</td></tr> : null}
      </tbody></table></div>
    </section>}

    <div className={`modal${createOpen ? ' show' : ''}`} aria-hidden={!createOpen} onMouseDown={(event) => { if (event.target === event.currentTarget) setCreateOpen(false); }}><div className="modal-card" role="dialog" aria-modal="true" aria-labelledby="createActTitle">
      <button className="modal-close" onClick={() => setCreateOpen(false)} aria-label="Закрыть">×</button><p className="eyebrow">НОВЫЙ ДОКУМЕНТ</p><h2 id="createActTitle">Добавить акт идентификации</h2>
      <form onSubmit={(event) => void createAct(event)}><div className="file-drop"><span>Выберите файл акта</span><span>{filePath ? filePath.split(/[\\/]/).pop() : 'Название выбранного файла будет сохранено'}</span><button className="file-drop-button" type="button" onClick={async () => { try { const path = await chooseAnyFile('Файл акта идентификации'); if (path) setFilePath(path); } catch (reason) { setCreateError((reason as Error).message); } }}>Выбрать файл</button></div>
        <p className="base-note">Сохранится только название файла. Сам документ не загружается.</p><p className="form-error" role="alert">{createError}</p><div className="modal-actions"><button type="button" className="text-button" onClick={() => setCreateOpen(false)}>Отмена</button><button className="primary-button" disabled={createBusy}>{createBusy ? 'Создаём…' : 'Создать акт'}</button></div>
      </form>
    </div></div>

    <div className={`modal${pickerOpen ? ' show' : ''}`} aria-hidden={!pickerOpen} onMouseDown={(event) => { if (event.target === event.currentTarget) setPickerOpen(false); }}><div className="modal-card picker-card" role="dialog" aria-modal="true" aria-labelledby="pickerTitle">
      <button className="modal-close" onClick={() => setPickerOpen(false)} aria-label="Закрыть">×</button><p className="eyebrow">БАЗА ЗАПЧАСТЕЙ</p><h2 id="pickerTitle">Добавить запчасть</h2><label>Поиск по артикулу или названию<input type="search" placeholder="Начните вводить артикул" autoComplete="off" value={query} onChange={(event) => setQuery(event.target.value)} /></label>
      <div className="part-picker-results">{!query.trim() ? <p className="empty-state">Введите артикул или название для поиска</p> : searching ? <p className="empty-state">Ищем запчасти…</p> : parts.map((part) => <div className="part-picker-row" key={part.partId}><div><b>{part.article}</b><span>{part.russianName || part.originalName || 'Без названия'}</span></div><button className="outline-button" onClick={() => void attachPart(part)}>Прикрепить</button></div>)}{query.trim() && !searching && parts.length === 0 ? <p className="empty-state">Ничего не найдено</p> : null}</div>
    </div></div>
  </AppShell>;
}
