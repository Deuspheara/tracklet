/** The end of an agent session: what was done, what was not, and what the agent says. */
import { z } from "zod";

const line = z.object({ call_id: z.string(), tool: z.string(), summary: z.string().nullable() });

export const recap = z.object({
  /** Read from the log of the calls, so not the agent's word. */
  done: z.array(line),
  not_done: z.array(line.extend({ status: z.string() })),
  /** The agent's own word; `null` when it flagged nothing. */
  reported: z.object({ not_done: z.array(z.string()), unsure: z.array(z.string()) }).nullable(),
});

export type Recap = z.infer<typeof recap>;
