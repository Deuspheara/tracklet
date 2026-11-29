/**
 * The server's policy forbids building code from text (`deploy/routes.caddy`); zod would try, to
 * compile its checks. Imported before anything parses.
 */
import { z } from "zod";

z.config({ jitless: true });
