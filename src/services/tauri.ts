import { invoke } from '@tauri-apps/api/core';
import type { AppErrorDto, AppErrorCode } from '../types/models';

export class AppError extends Error implements AppErrorDto {
  code: AppErrorCode;
  retryable: boolean;
  field?: string;

  constructor(value: AppErrorDto) {
    super(value.message);
    this.name = 'AppError';
    this.code = value.code;
    this.retryable = value.retryable;
    this.field = value.field;
  }
}

export async function invokeApp<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (import.meta.env.DEV && !('__TAURI_INTERNALS__' in window)) {
    const { previewInvoke } = await import('./preview');
    return previewInvoke<T>(command, args);
  }
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    if (error && typeof error === 'object' && 'code' in error && 'message' in error) {
      throw new AppError(error as AppErrorDto);
    }
    const inDesktop = '__TAURI_INTERNALS__' in window;
    throw new AppError({
      code: 'internal',
      message: inDesktop ? 'Не удалось выполнить операцию. Попробуйте ещё раз.' : 'Откройте приложение ABN Solution для работы с данными.',
      retryable: true,
    });
  }
}
