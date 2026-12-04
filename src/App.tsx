import { useEffect, useState } from 'react';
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

  if (route.screen === 'base') return <BasePage />;
  if (route.screen === 'acts') return <ActsPage />;
  if (route.screen === 'order') return <OrderPage orderId={route.orderId} />;
  return <HomePage />;
}
