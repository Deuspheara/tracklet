import { zodResolver } from "@hookform/resolvers/zod";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useForm } from "react-hook-form";
import { z } from "zod";
import { core } from "@/api/core";
import { errorMessage } from "@/api/errors";
import { sessionQuery } from "@/features/session/session";
import { suggestKey } from "@/features/settings/teams/team-key";
import { t } from "@/i18n";
import { AUTH_BUTTON, AUTH_FIELD, AuthCard, Problem } from "./auth-card";
import { slugOf } from "./slug";

const schema = z.object({
  name: z.string().trim().min(1, t("workspace.name")).max(120),
  slug: z.string().regex(/^[a-z0-9-]{2,40}$/, t("workspace.slugRule")),
  team: z.string().trim().min(1, t("workspace.team")).max(80),
});

const created = z.object({ slug: z.string() });

export function NewWorkspacePage({
  onCreated,
  onCancel,
}: {
  onCreated: (slug: string) => void;
  onCancel?: () => void;
}) {
  const client = useQueryClient();
  const form = useForm({
    resolver: zodResolver(schema),
    defaultValues: { name: "", slug: "", team: "" },
  });
  const create = useMutation({
    meta: { quiet: true },
    mutationFn: (input: z.output<typeof schema>) =>
      core("POST", "/workspaces", created, {
        name: input.name,
        slug: input.slug,
        team_name: input.team,
        team_key: suggestKey(input.team).padEnd(2, "X"),
      }),
    onSuccess: async ({ slug }) => {
      // Forgotten, so that the next page asks again and finds the new workspace.
      client.removeQueries({ queryKey: sessionQuery().queryKey });
      onCreated(slug);
    },
  });
  const errors = form.formState.errors;
  return (
    <AuthCard title={t("workspace.createTitle")}>
      <form
        noValidate
        className="flex w-full flex-col gap-3"
        onSubmit={form.handleSubmit((input) => create.mutate(input))}
      >
        <input
          aria-label={t("workspace.nameLabel")}
          placeholder={t("workspace.nameLabel")}
          className={AUTH_FIELD}
          maxLength={120}
          {...form.register("name", {
            onChange: (e) => {
              if (!form.formState.dirtyFields.slug) {
                form.setValue("slug", slugOf(e.target.value));
              }
            },
          })}
        />
        <input
          aria-label={t("workspace.addressLabel")}
          placeholder={t("workspace.addressHint")}
          className={AUTH_FIELD}
          {...form.register("slug")}
        />
        <input
          aria-label={t("workspace.teamLabel")}
          placeholder={t("workspace.teamHint")}
          className={AUTH_FIELD}
          maxLength={120}
          {...form.register("team")}
        />
        <Problem>
          {errors.name?.message ??
            errors.slug?.message ??
            errors.team?.message ??
            (create.error ? errorMessage(create.error) : undefined)}
        </Problem>
        <button type="submit" className={AUTH_BUTTON} disabled={create.isPending}>
          {t("workspace.create")}
        </button>
      </form>
      {onCancel && (
        <button type="button" className="mt-5 font-medium text-fg" onClick={onCancel}>
          {t("common.cancel")}
        </button>
      )}
    </AuthCard>
  );
}
