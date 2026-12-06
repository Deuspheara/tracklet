/** What the address bar of a list page keeps. */
import { z } from "zod";
import { displaySchema } from "./display/model";
import { parseFilter } from "./filter/model";

/** Validated search parameters of a list page; a hand-edited address cannot break it. */
export const listSearch = z.object({
  filter: z
    .unknown()
    .transform((raw) => parseFilter(raw))
    .optional(),
  display: displaySchema.optional().catch(undefined),
  /** The issue open beside the list, on a tablet. */
  issue: z.string().optional().catch(undefined),
});

export type ListSearch = z.input<typeof listSearch>;
