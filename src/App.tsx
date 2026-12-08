import { useEffect, useState } from 'react';
import { isTauri } from '@tauri-apps/api/core';
import { check } from '@tauri-apps/plugin-updater';
import type { Screen } from './types/models';
import { HomePage } from './pages/HomePage';
import { BasePage } from './pages/BasePage';
import { OrderPage } from './pages/OrderPage';
import { ActsPage } from './pages/ActsPage';

function currentRoute(): { screen: Screen; orderId: number | null } {
  const query = new URLSearchParams(window.location.search);
  const page = query.get('page');
  if (page === 'base' || page === 'acts') return { screen: page, orderId: null };
  if (page === 'order' || query.has('id')) return { screen: 'order', orderId: Number(query.get('id')) || null };
  return { screen: 'home', orderId: null };
}

export default function App() {
  const [route, setRoute] = useState(currentRoute);

  useEffect(() => {
    const onPopState = () => setRoute(currentRoute());
    window.addEventListener('popstate', onPopState);
    return () => window.removeEventListener('popstate', onPopState);
  }, []);

  useEffect(() => {
    if (!isTauri()) return;
    const timer = window.setTimeout(() => {
      void check().then(async (update) => {
        if (!update) return;
        const install = window.confirm(`Доступна версия ${update.version}. Установить обновление сейчас? Приложение закроется после запуска установщика.`);
        if (install) {
          try {
            await update.downloadAndInstall();
          } catch (error) {
            window.alert(`Не удалось установить обновление: ${error instanceof Error ? error.message : String(error)}`);
            await update.close();
          }
        } else {
          await update.close();
        }
      }).catch((error: unknown) => {
        console.warn('Не удалось проверить обновления ABN Solution', error);
      });
    }, 2500);
    return () => window.clearTimeout(timer);
  }, []);

  if (route.screen === 'base') return <BasePage />;
  if (route.screen === 'acts') return <ActsPage />;
  if (route.screen === 'order') return <OrderPage orderId={route.orderId} />;
  return <HomePage />;
}
