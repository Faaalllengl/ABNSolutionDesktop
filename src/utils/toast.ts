export function notify(message: string): void {
  window.dispatchEvent(new CustomEvent<string>('abn-toast', { detail: message }));
}
