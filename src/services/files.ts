import { open } from '@tauri-apps/plugin-dialog';

export async function chooseFile(extensions: string[], title: string): Promise<string | null> {
  const result = await open({
    title,
    multiple: false,
    directory: false,
    filters: [{ name: title, extensions }],
  });
  return typeof result === 'string' ? result : null;
}

export async function chooseAnyFile(title: string): Promise<string | null> {
  const result = await open({ title, multiple: false, directory: false });
  return typeof result === 'string' ? result : null;
}
