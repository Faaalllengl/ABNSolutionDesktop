import { useEffect, useRef, useState } from 'react';
import type { TnvedImportPreview } from '../types/models';
import { catalogApi } from '../services/catalog';
import { chooseFile } from '../services/files';
import { notify } from '../utils/toast';

export function TnvedImportDialog({ onClose, onApplied }: { onClose: () => void; onApplied: () => void | Promise<void> }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [filePath, setFilePath] = useState('');
  const [preview, setPreview] = useState<TnvedImportPreview | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

  useEffect(() => { if (!dialog.current?.open) dialog.current?.showModal(); }, []);

  const pickFile = async () => {
    setError('');
    try {
      const path = await chooseFile(['xlsx'], 'Файл с кодами ТН ВЭД');
      if (!path) return;
      setFilePath('');
      setPreview(null);
      setBusy(true);
      const result = await catalogApi.previewTnvedImport(path);
      setFilePath(path);
      setPreview(result);
    } catch (reason) { setError((reason as Error).message); }
    finally { setBusy(false); }
  };

  const apply = async (replaceExisting: boolean) => {
    if (!filePath) return;
    setBusy(true);
    setError('');
    try {
      const result = await catalogApi.applyTnvedImport(filePath, replaceExisting);
      dialog.current?.close();
      notify(`Коды ТН ВЭД обновлены: добавлено ${result.updated}, заменено ${result.replaced}, без изменений ${result.unchanged}, не найдено в базе ${result.unmatched}`);
      await onApplied();
    } catch (reason) { setError((reason as Error).message); }
    finally { setBusy(false); }
  };

  const close = () => { dialog.current?.close(); };
  const conflicts = preview?.rows.filter((row) => row.status === 'conflict') ?? [];
  const unmatched = preview?.rows.filter((row) => row.status === 'unmatched') ?? [];

  return <dialog className="identification-dialog tnved-import-dialog" ref={dialog} onClose={onClose} onClick={(event) => { if (event.target === event.currentTarget) close(); }}>
    <div className="identification-dialog-card">
      <header className="identification-dialog-header">
        <div><h2>Дополнить коды ТН ВЭД</h2><p>В XLSX на первом листе укажите артикул в столбце A и код ТН ВЭД в столбце B. Коды сохраняются в общей базе.</p></div>
        <button className="modal-close" onClick={close} aria-label="Закрыть">×</button>
      </header>
      <section className="identification-view tnved-import-body">
        <div className="identification-file-box"><strong>{filePath ? filePath.split(/[\\/]/).pop() : 'Файл Excel (.xlsx)'}</strong><span>{preview ? `Новых кодов: ${preview.newCodes} · Уже совпадают: ${preview.unchanged} · Конфликтов: ${preview.conflicts} · Нет артикула в базе: ${preview.unmatched}` : 'Выберите файл для сверки артикулов с общей базой.'}</span><button className="outline-button" disabled={busy} onClick={() => void pickFile()}>{busy ? 'Проверяем…' : preview ? 'Выбрать другой файл' : 'Выбрать XLSX'}</button></div>
        {conflicts.length ? <div className="tnved-conflict-list"><h3>В базе уже есть другие коды</h3><div className="table-wrap"><table className="items-table"><thead><tr><th>Артикул</th><th>Сейчас в базе</th><th>Код из файла</th></tr></thead><tbody>{conflicts.map((row) => <tr key={row.article}><td className="article">{row.article}</td><td>{row.currentCode}</td><td>{row.importedCode}</td></tr>)}</tbody></table></div></div> : null}
        {unmatched.length ? <div className="tnved-unmatched-list"><strong>Артикулы не найдены в базе</strong><span>{unmatched.slice(0, 8).map((row) => row.article).join(', ')}{unmatched.length > 8 ? ` и ещё ${unmatched.length - 8}` : ''}. Они пропущены.</span></div> : null}
        {error ? <p className="form-error" role="alert">{error}</p> : null}
        {preview ? <footer className="identification-dialog-footer"><span>Пустые коды будут заполнены в любом случае.</span><div>{preview.conflicts ? <><button className="outline-button" disabled={busy} onClick={() => void apply(false)}>{busy ? 'Сохраняем…' : 'Оставить существующие'}</button><button className="primary-button" disabled={busy} onClick={() => void apply(true)}>{busy ? 'Сохраняем…' : 'Заменить существующие'}</button></> : <button className="primary-button" disabled={busy} onClick={() => void apply(false)}>{busy ? 'Сохраняем…' : 'Записать в базу'}</button>}</div></footer> : null}
      </section>
    </div>
  </dialog>;
}
