import type { ImportSummary, Part, TnvedImportPreview, TnvedImportResult } from '../types/models';
import { invokeApp } from './tauri';

export const catalogApi = {
  search: (query: string) => invokeApp<Part[]>('catalog_search', { query }),
  update: (partId: number, update: Partial<Part>) => invokeApp<Part>('catalog_update_part', { partId, update }),
  setActRequirement: (partId: number, required: boolean) => invokeApp<Part>('catalog_set_act_requirement', { partId, required }),
  createTemplate: (mode: 'new' | 'missing') => invokeApp<{ fileName: string }>('catalog_create_update_template', { mode }),
  importUpdate: (filePath: string) => invokeApp<ImportSummary>('catalog_import_update', { filePath }),
  previewTnvedImport: (filePath: string) => invokeApp<TnvedImportPreview>('catalog_preview_tnved_import', { filePath }),
  applyTnvedImport: (filePath: string, replaceExisting: boolean) =>
    invokeApp<TnvedImportResult>('catalog_apply_tnved_import', { filePath, replaceExisting }),
};
