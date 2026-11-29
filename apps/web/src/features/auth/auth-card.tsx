/** The centred column of the pages seen before the app: sign-in, invitations, a new workspace. */
import type { ReactNode } from "react";

export const AUTH_FIELD =
  "h-12 w-full rounded-md border border-subtle bg-transparent px-3.5 text-base text-fg outline-none placeholder:text-fg-quaternary focus:border-brand";
export const AUTH_BUTTON =
  "h-12 w-full rounded-md border border-subtle bg-popover text-base text-fg hover:bg-popover-hover disabled:opacity-50";

export function AuthCard({ title, children }: { title: string; children: ReactNode }) {
  return (
    <main className="flex h-full flex-col items-center overflow-y-auto bg-canvas px-6 pt-[18vh] pb-10">
      <img src={`${import.meta.env.BASE_URL}favicon.svg`} alt="" className="size-11" />
      <div className="mt-10 flex w-full max-w-[284px] flex-col items-center gap-3 text-center">
        <h1 className="mb-3 text-[18px] font-medium text-fg">{title}</h1>
        {children}
      </div>
    </main>
  );
}

export function Problem({ children }: { children: string | undefined }) {
  return children ? (
    <p role="alert" className="self-start text-left text-danger">
      {children}
    </p>
  ) : null;
}
