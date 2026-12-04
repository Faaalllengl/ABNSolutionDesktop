import { invokeApp } from './tauri';

export interface TranslationSettings {
  configured: boolean;
  model: string;
}

export const settingsApi = {
  translation: () => invokeApp<TranslationSettings>('translation_settings_get'),
  saveTranslationSecret: (secret: string) => invokeApp<{ configured: boolean }>('translation_secret_set', { secret }),
  clearTranslationSecret: () => invokeApp<{ configured: boolean }>('translation_secret_clear'),
};
