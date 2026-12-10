import { z } from "zod";
import { t } from "@/i18n";

export const emailSchema = z.object({
  email: z
    .string()
    .trim()
    .pipe(z.email(t("auth.email.invalid"))),
});

/** The six digits the browser is mailed, however they were typed (`481 927`). */
export const codeSchema = z.object({
  code: z.string().refine((v) => /^\d{6}$/.test(v.replace(/[\s-]/g, "")), t("auth.code.invalid")),
});
