import { invokeApp } from './tauri';

export interface TranslationSettings {
  configured: boolean;
  model: string;
}

export const settingsApi = {
  translation: () => invokeApp<TranslationSettings>('translation_settings_get'),
  saveTranslationSecret: (secret: string) => invokeApp<{ configured: boolean }>('translation_secret_set', { secret }),
  clearTranslationSecret: () => invokeApp<{ configured: boolean }>('translation_secret_clear'),
  importLegacyDatabase: (filePath: string) => invokeApp<{ orders: number; parts: number; clients: number; clientsImportedFromLegacyFile: number }>('app_import_legacy_database', { filePath }),
};
