/** Who is signed in. */
import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { getSessionOptions, signOutMutation } from "@/api/generated/@tanstack/react-query.gen";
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
    // Nothing of the signed-out person stays in memory.
    client.clear();
  };
}

export function useSignOut(options?: { keepInvitation?: boolean }) {
  const leave = useLeave();
  const mutation = useMutation({ ...signOutMutation(), onSuccess: () => leave(options) });
  return () => mutation.mutate({});
}
