import { zodResolver } from "@hookform/resolvers/zod";
import { useState } from "react";
import { useForm } from "react-hook-form";
import { z } from "zod";
import { core } from "@/api/core";
import { CopyBlock, Field, Select, TextInput } from "@/components/tracklet/form";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { useWorkspace } from "@/features/workspace/context";
import { OWNER, ROLES } from "@/lib/roles";
import { useAdminAction } from "../admin-api";
import { inviteLink } from "./invite-link";

const schema = z.object({
  email: z.string().trim().pipe(z.email("Enter a valid email address")),
  role: z.coerce.number<string>().int().min(0).max(2),
  team: z.string(),
});

const invited = z.object({ token: z.string().nullable() });

export function InviteDialog({
  open,
  onOpenChange,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="gap-4 p-5 sm:max-w-md">
        <DialogTitle>Invite someone</DialogTitle>
        <DialogDescription>They get an email with a link to join.</DialogDescription>
        {open && <InviteForm onDone={() => onOpenChange(false)} />}
      </DialogContent>
    </Dialog>
  );
}

function InviteForm({ onDone }: { onDone: () => void }) {
  const { id: ws, directory } = useWorkspace();
  /** A development server hands the link back, since it may send no mail. */
  const [link, setLink] = useState<string | null>(null);
  const form = useForm({
    resolver: zodResolver(schema),
    defaultValues: { email: "", role: "1", team: directory.teams[0]?.id ?? "" },
  });
  const invite = useAdminAction(ws, (input: z.output<typeof schema>) =>
    core("POST", `/workspaces/${ws}/invitations`, invited, {
      email: input.email,
      role: input.role,
      team_id: input.team || null,
    }),
  );
  if (link) {
    return (
      <>
        <CopyBlock label="Invitation link" value={link} />
        <Button onClick={onDone}>Done</Button>
      </>
    );
  }
  return (
    <form
      noValidate
      className="flex flex-col gap-3"
      onSubmit={form.handleSubmit((input) =>
        invite.mutate(input, {
          onSuccess: ({ token }) => (token ? setLink(inviteLink(token)) : onDone()),
        }),
      )}
    >
      <Field label="Email">
        {(id) => <TextInput id={id} type="email" autoFocus {...form.register("email")} />}
      </Field>
      {form.formState.errors.email && (
        <p role="alert" className="text-xs text-danger">
          {form.formState.errors.email.message}
        </p>
      )}
      <Field label="Role">
        {(id) => (
          <Select id={id} {...form.register("role")}>
            {ROLES.slice(0, OWNER).map((role, value) => (
              <option key={role} value={value}>
                {role}
              </option>
            ))}
          </Select>
        )}
      </Field>
      <Field label="Team">
        {(id) => (
          <Select id={id} {...form.register("team")}>
            <option value="">No team yet</option>
            {directory.teams.map((t) => (
              <option key={t.id} value={t.id}>
                {t.name}
              </option>
            ))}
          </Select>
        )}
      </Field>
      <Button type="submit" disabled={invite.isPending}>
        {invite.isPending ? "Sending..." : "Send invitation"}
      </Button>
    </form>
  );
}
