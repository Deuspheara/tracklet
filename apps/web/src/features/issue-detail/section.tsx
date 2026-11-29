import type { ReactNode } from "react";

/** A titled list under an issue's text, with one button of its own. */
export function Section({
  title,
  action,
  children,
}: {
  title: string;
  action?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section aria-label={title} className="mt-4">
      <div className="flex h-8 items-center justify-between border-b border-subtle">
        <h2 className="font-medium text-fg-tertiary">{title}</h2>
        {action}
      </div>
      <div className="-mx-2 mt-1">{children}</div>
    </section>
  );
}
