/**
 * Where an issue picked in a list opens. By default on its own page; a tablet's split view opens
 * it beside the list instead, and says which one is open.
 */
import { createContext, use } from "react";

export interface IssueOpener {
  /** The identifier of the issue open beside the list. */
  current?: string;
  open(identifier: string): void;
}

export const IssueOpenerContext = createContext<IssueOpener | null>(null);

/** The split view the list is in, if any. */
export const useIssueOpener = () => use(IssueOpenerContext);
