/** Who is signed in. */
import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { getSessionOptions, signOutMutation } from "@/api/generated/@tanstack/react-query.gen";

export const sessionQuery = () => queryOptions({ ...getSessionOptions(), staleTime: 5 * 60_000 });

export function useSignOut() {
  const client = useQueryClient();
  const navigate = useNavigate();
  const mutation = useMutation({
    ...signOutMutation(),
    onSuccess: async () => {
      await navigate({ to: "/sign-in" });
      // Nothing of the signed-out person stays in memory.
      client.clear();
    },
  });
  return () => mutation.mutate({});
}
