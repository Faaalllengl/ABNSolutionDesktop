import { useEffect, useState } from 'react';
import type { Part } from '../types/models';
import { catalogApi } from '../services/catalog';
import { chooseFile } from '../services/files';
import { notify } from '../utils/toast';
import { AppShell } from '../components/AppShell';
import { PageMessage } from '../components/PageMessage';
import { TnvedImportDialog } from '../components/TnvedImportDialog';

function complete(part: Part): boolean {
  return Boolean(part.russianName?.trim()) && part.unitWeightKg !== null && part.unitWeightKg !== undefined && Boolean(part.tnvedCode?.trim());
}

export function BasePage() {
  const [parts, setParts] = useState<Part[]>([]);
  const [search, setSearch] = useState('');
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [modal, setModal] = useState(false);
  const [modalError, setModalError] = useState('');
  const [tnvedImportOpen, setTnvedImportOpen] = useState(false);

  useEffect(() => {
    let active = true;
    const timer = window.setTimeout(() => {
      setLoading(true);
      catalogApi.search(search).then((rows) => { if (active) { setParts(rows); setError(''); } })
        .catch((reason: Error) => { if (active) setError(reason.message); })
        .finally(() => { if (active) setLoading(false); });
    }, 180);
    return () => { active = false; window.clearTimeout(timer); };
  }, [search]);

  const updateField = async (part: Part, key: 'russianName' | 'unitWeightKg' | 'tnvedCode' | 'oktruCode', raw: string) => {
    const old = part;
    const value = key === 'unitWeightKg' ? (raw === '' ? null : Number(raw)) : raw;
    const updated = { ...part, [key]: value };
    setParts((rows) => rows.map((row) => row.partId === part.partId ? updated : row));
    try { await catalogApi.update(part.partId, updated); notify(`Сохранено: ${part.article}`); }
    catch (reason) { setParts((rows) => rows.map((row) => row.partId === part.partId ? old : row)); notify((reason as Error).message); }
  };

  const toggleAct = async (part: Part, required: boolean) => {
    setParts((rows) => rows.map((row) => row.partId === part.partId ? { ...row, requiresIdentificationAct: required } : row));
    try { await catalogApi.setActRequirement(part.partId, required); notify(`${part.article}: ${required ? 'требуется акт' : 'требование снято'}`); }
    catch (reason) {
      setParts((rows) => rows.map((row) => row.partId === part.partId ? part : row));
      notify((reason as Error).message);
    }
  };

  const createTemplate = async (mode: 'new' | 'missing') => {
    setModalError('');
    try {
      const result = await catalogApi.createTemplate(mode);
      setModal(false);
      notify(`Шаблон создан: ${result.fileName}`);
    } catch (reason) { setModalError((reason as Error).message); }
  };

  const importTemplate = async () => {
    setModalError('');
    try {
      const path = await chooseFile(['xlsx'], 'Файл пополнения базы');
      if (!path) return;
      const result = await catalogApi.importUpdate(path);
      setModal(false);
      const refreshed = await catalogApi.search(search);
      setParts(refreshed);
      notify(`База обновлена: ${result.inserted + result.updated} строк`);
    } catch (reason) { setModalError((reason as Error).message); }
  };

  return <AppShell screen="base" title="База запчастей" eyebrow="ABN SOLUTION / СПРАВОЧНИК"
    actions={<a className="outline-button" href="/?page=home">← На главную</a>} footer="Редактирование справочника">
    <div className="breadcrumbs"><a href="/?page=home">Главная</a><span>›</span><b>База запчастей</b></div>
    <section className="base-summary"><div><p className="muted">Единый справочник деталей поставщиков</p><h2>Great Plains <span className="base-count" id="baseCount">{parts.length} позиций</span></h2></div><div className="base-legend"><span><i className="legend-dot filled" />Данные заполнены</span><span><i className="legend-dot empty" />Требует проверки</span></div></section>
    <article className="panel base-panel">
      <div className="panel-heading"><div><p className="eyebrow">СПРАВОЧНИК</p><h3>Все запчасти</h3></div>
        <div className="base-actions"><label className="search-box base-search" htmlFor="partsSearch"><span aria-hidden="true">⌕</span><input id="partsSearch" type="search" placeholder="Артикул или название" value={search} onChange={(event) => setSearch(event.target.value)} /></label><button className="outline-button" onClick={() => setTnvedImportOpen(true)}>Дополнить коды ТН ВЭД</button><button className="outline-button" onClick={() => void createTemplate('missing')}>Дополнить базу данных</button><button className="primary-button" onClick={() => { setModalError(''); setModal(true); }}>Пополнить базу данных</button></div>
      </div>
      <div className="base-note">Признак «Требуется акт» хранится в карточке запчасти и применяется во всех заказах. Его можно изменить здесь.</div>
      {error ? <PageMessage error={error} /> : <div className="table-wrap base-table-wrap"><table className="parts-table"><thead><tr><th>АРТИКУЛ</th><th>АНГЛИЙСКОЕ НАЗВАНИЕ</th><th>РУССКОЕ НАЗВАНИЕ</th><th>ВЕС, КГ</th><th>ТН ВЭД</th><th>ПРИКРЕПЛЁННЫЙ АКТ</th><th>ТРЕБУЕТСЯ АКТ</th><th>ОКТРУ</th><th>СТАТУС</th></tr></thead><tbody>
        {loading ? <tr><td colSpan={9} className="table-loading-row">Загрузка справочника…</td></tr> : parts.map((part) => { const ready = complete(part); return <tr className={ready ? '' : 'needs-review'} key={part.partId}>
          <td><b className="article-value">{part.article}</b></td><td className="base-english">{part.originalName}</td>
          <td><input className="base-input" defaultValue={part.russianName ?? ''} placeholder="Заполнить" onBlur={(event) => { if (event.target.value !== (part.russianName ?? '')) void updateField(part, 'russianName', event.target.value); }} /></td>
          <td><input className="base-input short" type="number" min="0" step="0.001" defaultValue={part.unitWeightKg ?? ''} placeholder="—" onBlur={(event) => { if (event.target.value !== String(part.unitWeightKg ?? '')) void updateField(part, 'unitWeightKg', event.target.value); }} /></td>
          <td><input className="base-input" defaultValue={part.tnvedCode ?? ''} placeholder="Заполнить" onBlur={(event) => { if (event.target.value !== (part.tnvedCode ?? '')) void updateField(part, 'tnvedCode', event.target.value); }} /></td>
          <td className="act-name-cell">{part.identificationActNames || <span className="muted">—</span>}</td>
          <td><label className="identification-requirement-control"><input className="identification-requirement-toggle" type="checkbox" checked={part.requiresIdentificationAct} onChange={(event) => void toggleAct(part, event.target.checked)} aria-label={`Требуется акт для артикула ${part.article}`} /><span>{part.requiresIdentificationAct ? 'Да' : 'Нет'}</span></label></td>
          <td><input className="base-input" defaultValue={part.oktruCode ?? ''} placeholder="Не указан" onBlur={(event) => { if (event.target.value !== (part.oktruCode ?? '')) void updateField(part, 'oktruCode', event.target.value); }} /></td>
          <td><span className={`review-status${ready ? ' complete' : ''}`}>{ready ? 'Заполнено' : 'Требует проверки'}</span></td>
        </tr>; })}{!loading && parts.length === 0 ? <tr><td colSpan={9} className="empty-state">Ничего не найдено</td></tr> : null}
      </tbody></table></div>}
    </article>
    <div className={`modal${modal ? ' show' : ''}`} aria-hidden={!modal} onMouseDown={(event) => { if (event.target === event.currentTarget) setModal(false); }}><div className="modal-card" role="dialog" aria-modal="true" aria-labelledby="baseModalTitle">
      <button className="modal-close" onClick={() => setModal(false)} aria-label="Закрыть">×</button><p className="eyebrow">БАЗА ЗАПЧАСТЕЙ / ПОПОЛНЕНИЕ</p><h2 id="baseModalTitle">Пополнить базу данных</h2><p className="modal-caption">Создайте шаблон в папке BaseUpdate, заполните его и затем выберите готовый файл.</p>
      <div className="base-update-choice"><button className="primary-button" onClick={() => void createTemplate('new')}>Создать новый шаблон</button><button className="outline-button" onClick={() => void importTemplate()}>Пополнить из существующего</button></div><p className="form-error" role="alert">{modalError}</p>
    </div></div>
    {tnvedImportOpen ? <TnvedImportDialog onClose={() => setTnvedImportOpen(false)} onApplied={async () => setParts(await catalogApi.search(search))} /> : null}
  </AppShell>;
}
