import type { IdentificationAct, IdentificationActSummary, ImportSummary, Part } from '../types/models';
import { invokeApp } from './tauri';

export const actsApi = {
  list: () => invokeApp<IdentificationActSummary[]>('acts_list'),
  get: (actId: number) => invokeApp<IdentificationAct>('act_get', { actId }),
  create: (name: string) => invokeApp<IdentificationActSummary>('act_create', { name }),
  delete: (actId: number) => invokeApp<void>('act_delete', { actId }),
  addPart: (actId: number, partId: number) => invokeApp<void>('act_add_part', { actId, partId }),
  removePart: (actId: number, partId: number) => invokeApp<void>('act_remove_part', { actId, partId }),
  import: (actId: number, filePath: string) => invokeApp<ImportSummary>('act_import_xlsx', { actId, filePath }),
  findParts: (query: string) => invokeApp<Part[]>('catalog_search', { query }),
};
