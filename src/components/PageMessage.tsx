interface PageMessageProps {
  loading?: boolean;
  error?: string;
  empty?: string;
}

export function PageMessage({ loading = false, error, empty }: PageMessageProps) {
  if (loading) return <div className="page-message" role="status">Загрузка…</div>;
  if (error) return <div className="page-message page-message-error" role="alert">{error}</div>;
  if (empty) return <div className="page-message">{empty}</div>;
  return null;
}
