import { z } from "zod";

export const emailSchema = z.object({
  email: z.string().trim().pipe(z.email("Enter a valid email address")),
});

/** The six digits the browser is mailed, however they were typed (`481 927`). */
export const codeSchema = z.object({
  code: z
    .string()
    .refine((v) => /^\d{6}$/.test(v.replace(/[\s-]/g, "")), "The code has six digits"),
});
