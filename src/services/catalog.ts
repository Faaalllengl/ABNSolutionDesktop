import type { ImportSummary, Part } from '../types/models';
import { invokeApp } from './tauri';

export const catalogApi = {
  search: (query: string) => invokeApp<Part[]>('catalog_search', { query }),
  update: (partId: number, update: Partial<Part>) => invokeApp<Part>('catalog_update_part', { partId, update }),
  setActRequirement: (partId: number, required: boolean) => invokeApp<Part>('catalog_set_act_requirement', { partId, required }),
  createTemplate: (mode: 'new' | 'missing') => invokeApp<{ fileName: string }>('catalog_create_update_template', { mode }),
  importUpdate: (filePath: string) => invokeApp<ImportSummary>('catalog_import_update', { filePath }),
};
