import { useEffect, useState, type ReactNode } from 'react';
import type { Screen } from '../types/models';

interface AppShellProps {
  screen: Screen;
  title: string;
  eyebrow: string;
  actions?: ReactNode;
  children: ReactNode;
  footer?: ReactNode;
}

const navigation: { screen: Screen; label: string; icon: string }[] = [
  { screen: 'home', label: 'Главная', icon: '⌂' },
  { screen: 'base', label: 'База', icon: '▦' },
  { screen: 'acts', label: 'Акты идентификации', icon: '▤' },
];

export function AppShell({ screen, title, eyebrow, actions, children, footer }: AppShellProps) {
  const [collapsed, setCollapsed] = useState(() => localStorage.getItem('abn-sidebar-collapsed') === 'true');

  useEffect(() => {
    localStorage.setItem('abn-sidebar-collapsed', String(collapsed));
  }, [collapsed]);

  return (
    <div className={`app-shell${screen === 'base' ? ' base-page' : ''}${screen === 'order' ? ' order-page' : ''}`}>
      <aside className={`sidebar${collapsed ? ' collapsed' : ''}`}>
        <div className="brand-mark" aria-label="ABN Solution">ABN<span>.</span></div>
        <nav className="main-nav" aria-label="Основная навигация">
          {navigation.map((item) => (
            <a className={`nav-item${screen === item.screen ? ' active' : ''}`} href={`/?page=${item.screen}`} key={item.screen} title={item.label}>
              <span className="nav-icon" aria-hidden="true">{item.icon}</span><span className="nav-label">{item.label}</span>
            </a>
          ))}
        </nav>
        <div className="sidebar-bottom">
          <button className="collapse-button" onClick={() => setCollapsed((value) => !value)} title={collapsed ? 'Развернуть меню' : 'Свернуть меню'}>
            <span aria-hidden="true">{collapsed ? '›' : '‹'}</span><span className="nav-label">{collapsed ? 'Развернуть' : 'Свернуть'}</span>
          </button>
        </div>
      </aside>
      <main className="main-content">
        <header className="topbar">
          <div><p className="eyebrow">{eyebrow}</p><h1>{title}</h1></div>
          {actions ? <div className="topbar-actions">{actions}</div> : null}
        </header>
        {children}
        <footer className="page-footer">
          <span>ABN Solution · локальная система управления заказами</span>
          {footer}
        </footer>
      </main>
      <ToastHost />
    </div>
  );
}

function ToastHost() {
  const [message, setMessage] = useState('');
  useEffect(() => {
    let timer = 0;
    const show = (event: Event) => {
      setMessage((event as CustomEvent<string>).detail);
      window.clearTimeout(timer);
      timer = window.setTimeout(() => setMessage(''), 2800);
    };
    window.addEventListener('abn-toast', show);
    return () => {
      window.removeEventListener('abn-toast', show);
      window.clearTimeout(timer);
    };
  }, []);
  return <div className={`toast${message ? ' show' : ''}`} role="status" aria-live="polite">{message}</div>;
}
