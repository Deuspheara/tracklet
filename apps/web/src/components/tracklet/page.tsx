/** The layout of pages that are read from top to bottom: settings, forms, overviews. */
import { cn } from "cn";
import type { ReactNode } from "react";

export function Page({
  title,
  description,
  actions,
  children,
  wide = false,
}: {
  title: string;
  description?: string;
  actions?: ReactNode;
  children: ReactNode;
  wide?: boolean;
}) {
  return (
    <div className="min-h-0 flex-1 overflow-y-auto">
      <div
        className={cn(
          "mx-auto w-full px-6 pt-10 pb-16 sm:px-10 sm:pt-16",
          wide ? "max-w-[1180px]" : "max-w-[720px]",
        )}
      >
        <div className="flex flex-wrap items-center justify-between gap-3">
          <h2 className="text-heading font-medium text-fg">{title}</h2>
          {actions}
        </div>
        {description && <p className="mt-1 text-fg-tertiary">{description}</p>}
        <div className="mt-6 flex flex-col gap-8">{children}</div>
      </div>
    </div>
  );
}

export function Section({
  title,
  description,
  actions,
  children,
}: {
  title: string;
  description?: string;
  actions?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section aria-label={title} className="flex flex-col gap-3">
      <div className="flex flex-wrap items-end justify-between gap-2">
        <div className="min-w-0 flex-1 basis-64">
          <h3 className="text-title font-medium text-fg">{title}</h3>
          {description && <p className="text-fg-tertiary">{description}</p>}
        </div>
        {actions}
      </div>
      {children}
    </section>
  );
}

/** A bordered list of rows separated by hairlines. */
export function List({ children, empty }: { children: ReactNode[]; empty: string }) {
  return (
    <ul className="divide-y divide-subtle rounded-(--radius-card) border border-subtle bg-raised">
      {children.length ? (
        children
      ) : (
        <li className="px-4 py-6 text-center text-fg-tertiary">{empty}</li>
      )}
    </ul>
  );
}

export function Row({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <li className={cn("flex min-h-15 flex-wrap items-center gap-3 px-4 py-2", className)}>
      {children}
    </li>
  );
}

/** A card holding one remark, where there is nothing to set up yet. */
export function Note({ children }: { children: ReactNode }) {
  return (
    <p className="rounded-(--radius-card) border border-subtle bg-raised px-4 py-6 text-center text-fg-tertiary">
      {children}
    </p>
  );
}

/** A setting with its explanation on the left and its control on the right. */
export function Setting({
  title,
  description,
  children,
}: {
  title: string;
  description?: string;
  children: ReactNode;
}) {
  return (
    <Row className="justify-between">
      {/* A long explanation wraps beside its control; on a narrow screen the control goes under. */}
      <div className="min-w-0 flex-1 basis-64">
        <p className="font-medium text-fg">{title}</p>
        {description && <p className="text-xs text-fg-tertiary">{description}</p>}
      </div>
      {children}
    </Row>
  );
}
