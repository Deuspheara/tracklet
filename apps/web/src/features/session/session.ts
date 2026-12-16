/** Who is signed in. */
import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import {
  authOptionsQueryKey,
  getSessionOptions,
  signOutMutation,
} from "@/api/generated/@tanstack/react-query.gen";
import { announceSignOut, forgetPerson } from "./forget";

export const sessionQuery = () => queryOptions({ ...getSessionOptions(), staleTime: 5 * 60_000 });

/**
 * What this tab does once the server has ended the session: forget the person, tell the other
 * tabs, and show the sign-in page.
 */
export function useLeave() {
  const client = useQueryClient();
  const navigate = useNavigate();
  return async (options?: { keepInvitation?: boolean }) => {
    forgetPerson(options);
    announceSignOut();
    await navigate({ to: "/sign-in" });
    // Nothing of the signed-out person stays in memory. How the server lets people in is no one's,
    // and the sign-in page is already showing it.
    const theirs = authOptionsQueryKey()[0]._id;
    client.removeQueries({
      predicate: (query) => (query.queryKey[0] as { _id?: string })._id !== theirs,
    });
    client.getMutationCache().clear();
  };
}

export function useSignOut(options?: { keepInvitation?: boolean }) {
  const leave = useLeave();
  const mutation = useMutation({ ...signOutMutation(), onSuccess: () => leave(options) });
  return () => mutation.mutate({});
}
