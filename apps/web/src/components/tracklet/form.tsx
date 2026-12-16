/** The form controls of settings and editing screens, in the desktop's look. */

import { cn } from "cn";
import { Copy } from "lucide-react";
import { type ComponentProps, type ReactNode, useId, useState } from "react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { t } from "@/i18n";
import { IconButton } from "./icon-button";

export const FIELD =
  "ui-field h-7 min-w-0 rounded-(--radius-item) border border-strong bg-control px-2.5 text-fg outline-none placeholder:text-fg-quaternary focus:border-brand disabled:opacity-60";

export function TextInput({ className, ...props }: ComponentProps<"input">) {
  return <input className={cn(FIELD, className)} {...props} />;
}

/** The browser's own file picker, its button drawn like the others. */
export function FileInput({ className, ...props }: ComponentProps<"input">) {
  return (
    <input
      type="file"
      className={cn(
        "text-fg-secondary file:mr-3 file:h-7 file:cursor-pointer file:rounded-(--radius-item) file:border file:border-strong file:bg-control file:px-2.5 file:text-fg disabled:opacity-60 pointer-coarse:file:h-9",
        className,
      )}
      {...props}
    />
  );
}

/** The browser's own list: it works with every keyboard, screen reader and phone. */
export function Select({ className, ...props }: ComponentProps<"select">) {
  return <select className={cn(FIELD, "field-select bg-popover", className)} {...props} />;
}

/** A label above its control. */
export function Field({
  label,
  hint,
  children,
}: {
  label: string;
  hint?: string;
  children: (id: string) => ReactNode;
}) {
  const id = useId();
  return (
    <div className="flex flex-col gap-1.5">
      <label htmlFor={id} className="font-medium text-fg">
        {label}
      </label>
      {children(id)}
      {hint && <p className="text-xs text-fg-tertiary">{hint}</p>}
    </div>
  );
}

/** Text edited in place: saved on Enter or when left, put back on Escape. */
export function EditableText({
  value,
  onSave,
  required = true,
  className,
  ...props
}: Omit<ComponentProps<"input">, "value" | "onChange"> & {
  value: string;
  onSave: (value: string) => void;
  /** Whether an emptied field is a mistake rather than a value. */
  required?: boolean;
}) {
  const [draft, setDraft] = useState<string | null>(null);
  return (
    <input
      {...props}
      className={cn(FIELD, className)}
      value={draft ?? value}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={(e) => {
        const next = e.currentTarget.value.trim();
        if (draft !== null && next !== value && (next || !required)) onSave(next);
        setDraft(null);
      }}
      onKeyDown={(e) => {
        if (e.key === "Enter") e.currentTarget.blur();
        if (e.key === "Escape") {
          e.stopPropagation();
          const field = e.currentTarget;
          field.value = value;
          setDraft(null);
          requestAnimationFrame(() => field.blur());
        }
      }}
    />
  );
}

/** A button that asks once before doing something that cannot be taken back. */
export function ConfirmButton({
  title,
  description,
  confirm,
  onConfirm,
  trigger,
}: {
  title: string;
  description: string;
  /** The label of the button that does it. */
  confirm: string;
  onConfirm: () => void;
  trigger: (open: () => void) => ReactNode;
}) {
  const [open, setOpen] = useState(false);
  return (
    <>
      {trigger(() => setOpen(true))}
      <Dialog open={open} onOpenChange={setOpen}>
        <DialogContent showCloseButton={false} className="gap-3 p-5 sm:max-w-md">
          <DialogTitle>{title}</DialogTitle>
          <DialogDescription>{description}</DialogDescription>
          <div className="mt-1 flex justify-end gap-2">
            <Button variant="outline" onClick={() => setOpen(false)}>
              {t("common.cancel")}
            </Button>
            <Button
              variant="destructive"
              onClick={() => {
                setOpen(false);
                onConfirm();
              }}
            >
              {confirm}
            </Button>
          </div>
        </DialogContent>
      </Dialog>
    </>
  );
}

export function copyText(value: string, said = t("chrome.copied")) {
  navigator.clipboard.writeText(value).then(
    () => toast.success(said),
    () => toast.error(t("chrome.noClipboard")),
  );
}

/** Something to paste elsewhere: shown as written, with a copy button. */
export function CopyBlock({
  label,
  value,
  shown = value,
}: {
  label: string;
  value: string;
  /** What to display when the value itself should not be, such as a key. */
  shown?: string;
}) {
  return (
    <figure
      aria-label={label}
      className="m-0 flex items-start gap-1 rounded-lg border border-subtle bg-raised py-1 pr-1 pl-3"
    >
      <pre className="min-w-0 flex-1 overflow-x-auto py-1.5 font-mono text-xs text-fg">{shown}</pre>
      <IconButton
        label={t("chrome.copyWhat", { what: label.toLowerCase() })}
        onClick={() => copyText(value)}
      >
        <Copy size={14} />
      </IconButton>
    </figure>
  );
}
