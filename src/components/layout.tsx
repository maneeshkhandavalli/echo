import type { ReactNode } from "react";
import s from "./layout.module.css";

export function Page({ title, subtitle, actions, children }: {
  title: string;
  subtitle?: ReactNode;
  actions?: ReactNode;
  children: ReactNode;
}) {
  return (
    <div className={s.page}>
      <div className={s.pageInner}>
        <header className={s.pageHeader}>
          <div>
            <h1 className={s.pageTitle}>{title}</h1>
            {subtitle && <p className={s.pageSubtitle}>{subtitle}</p>}
          </div>
          {actions}
        </header>
        {children}
      </div>
    </div>
  );
}

export function Section({ title, description, children, id }: {
  title: string;
  description?: ReactNode;
  children: ReactNode;
  id?: string;
}) {
  return (
    <section className={s.section} id={id} aria-label={title}>
      <header className={s.sectionHeader}>
        <h2 className={s.sectionTitle}>{title}</h2>
        {description && <p className={s.sectionDescription}>{description}</p>}
      </header>
      <div className={s.card}>{children}</div>
    </section>
  );
}

export function Row({ label, description, error, children }: {
  label: ReactNode;
  description?: ReactNode;
  error?: string | null;
  children?: ReactNode;
}) {
  return (
    <div className={s.row}>
      <div className={s.rowText}>
        <div className={s.rowLabel}>{label}</div>
        {description && <div className={s.rowDescription}>{description}</div>}
        {error && (
          <div className={s.rowError} role="alert">
            {error}
          </div>
        )}
      </div>
      {children && <div className={s.rowControl}>{children}</div>}
    </div>
  );
}

export function EmptyState({ icon, title, body, action }: {
  icon: ReactNode;
  title: string;
  body?: ReactNode;
  action?: ReactNode;
}) {
  return (
    <div className={s.empty}>
      <div className={s.emptyIcon}>{icon}</div>
      <p className={s.emptyTitle}>{title}</p>
      {body && <p className={s.emptyBody}>{body}</p>}
      {action && <div className={s.emptyAction}>{action}</div>}
    </div>
  );
}
