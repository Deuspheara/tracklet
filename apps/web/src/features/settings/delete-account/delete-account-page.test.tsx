import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { HttpResponse, http } from "msw";
import type { ReactNode } from "react";
import { expect, test, vi } from "vitest";
import type { DeletionPreview } from "@/api/generated";
import { InWorkspace, testClient } from "@/test/render";
import { api, server } from "@/test/server";
import { DeleteAccountPage } from "./delete-account-page";

const navigate = vi.fn();
vi.mock("@tanstack/react-router", () => ({
  useNavigate: () => navigate,
  Link: ({ children, params }: { children?: ReactNode; params?: Record<string, string> }) => (
    <a href={`/${params?.slug}/settings/members`}>{children}</a>
  ),
}));
vi.mock("@/features/shell/page-header", () => ({ PageHeader: () => null }));

const member: DeletionPreview = {
  email: "ada@acme.test",
  workspaces: [
    {
      id: "w1",
      slug: "acme",
      name: "Acme",
      outcome: "leave",
      other_members: 3,
      personal_rows: 4,
    },
  ],
  goes: { sessions: 2, devices: 0, api_keys: 1, connected_apps: 0 },
  deleted_name: "Deleted user",
  workspace_deletion_supported: false,
};

function show() {
  render(
    <InWorkspace client={testClient()}>
      <DeleteAccountPage />
    </InWorkspace>,
  );
  return userEvent.setup();
}

test("shows what goes and stays, mails a code, refuses a wrong one, then deletes and signs out", async () => {
  const sent: unknown[] = [];
  server.use(
    http.get(api("/account/deletion"), () => HttpResponse.json(member)),
    http.post(api("/account/deletion/code"), ({ request }) => {
      sent.push(request.headers.get("x-tracklet-web"));
      return HttpResponse.json({ done: true });
    }),
    http.post(api("/account/deletion"), async ({ request }) => {
      const body = (await request.json()) as { code: string; delete_workspaces: string[] };
      sent.push(body);
      return body.code === "481927"
        ? HttpResponse.json({ done: true })
        : HttpResponse.json({ error: "invalid or expired code" }, { status: 400 });
    }),
  );
  const user = show();

  expect(await screen.findByText(/ada@acme\.test\)/)).toBeVisible();
  expect(screen.getByText(/2 signed-in browsers and apps and 1 API key/)).toBeVisible();
  expect(screen.getByText(/shown as written by “Deleted user”/)).toBeVisible();
  expect(screen.getByText("You leave it. What you wrote stays.")).toBeVisible();

  await user.click(screen.getByRole("button", { name: "Send code" }));
  const code = await screen.findByLabelText("Deletion code");
  await user.type(code, "000000{Enter}");
  expect(await screen.findByRole("alert")).toHaveTextContent(/wrong or has expired/);
  expect(navigate).not.toHaveBeenCalled();

  await user.clear(code);
  await user.type(code, "481927{Enter}");
  await vi.waitFor(() => expect(navigate).toHaveBeenCalledWith({ to: "/sign-in" }));
  expect(sent).toEqual([
    "1",
    { code: "000000", delete_workspaces: [] },
    { code: "481927", delete_workspaces: [] },
  ]);
});

test("a workspace without another owner, or with nobody else, stops the deletion", async () => {
  server.use(
    http.get(api("/account/deletion"), () =>
      HttpResponse.json({
        ...member,
        workspaces: [
          { ...member.workspaces[0], outcome: "handover_needed", other_members: 1 },
          {
            id: "w2",
            slug: "solo",
            name: "Solo",
            outcome: "deleted_with_you",
            other_members: 0,
            personal_rows: 0,
          },
        ],
      }),
    ),
  );
  show();

  expect(await screen.findByText(/only owner and 1 other person is in it/)).toBeVisible();
  expect(screen.getByRole("link", { name: "Choose another owner" })).toHaveAttribute(
    "href",
    "/acme/settings/members",
  );
  expect(
    screen.getByText(/are deleted with your account, including what former members added there/),
  ).toBeVisible();
  expect(screen.getByRole("status")).toHaveTextContent(/another member owner/);
  expect(screen.getByRole("button", { name: "Send code" })).toBeDisabled();
});

test("a refusal shows what holds now", async () => {
  const solo: DeletionPreview = {
    ...member,
    workspaces: [
      ...member.workspaces,
      {
        id: "w2",
        slug: "solo",
        name: "Solo",
        outcome: "deleted_with_you",
        other_members: 0,
        personal_rows: 0,
      },
    ],
  };
  server.use(
    http.get(api("/account/deletion"), () => HttpResponse.json(member)),
    http.post(api("/account/deletion/code"), () => HttpResponse.json({ done: true })),
    http.post(api("/account/deletion"), () =>
      HttpResponse.json(
        { error: "changed", reason: "preview_changed", preview: solo },
        { status: 409 },
      ),
    ),
  );
  const user = show();

  await user.click(await screen.findByRole("button", { name: "Send code" }));
  await user.type(await screen.findByLabelText("Deletion code"), "481927{Enter}");
  expect(await screen.findByRole("alert")).toHaveTextContent(/has changed/);
  expect(await screen.findByText("Solo")).toBeVisible();
  expect(screen.getByRole("status")).toHaveTextContent(/cannot be deleted with your account yet/);
  expect(screen.getByRole("button", { name: "Delete account" })).toBeDisabled();
});
