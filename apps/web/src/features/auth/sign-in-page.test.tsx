import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { HttpResponse, http } from "msw";
import { expect, test, vi } from "vitest";
import { testClient } from "@/test/render";
import { api, server } from "@/test/server";
import { SignInPage } from "./sign-in-page";

const session = { account: { id: "a", email: "ada@acme.test", name: "Ada" }, workspaces: [] };

function show() {
  const onSignedIn = vi.fn();
  render(
    <QueryClientProvider client={testClient()}>
      <SignInPage onSignedIn={onSignedIn} />
    </QueryClientProvider>,
  );
  return { onSignedIn, user: userEvent.setup() };
}

test("asks for the address, then the code, and reports a wrong one", async () => {
  const asked: unknown[] = [];
  server.use(
    http.get(api("/auth/options"), () => HttpResponse.json({ dev_sign_in: false })),
    http.post(api("/auth/email"), async ({ request }) => {
      asked.push(request.headers.get("x-tracklet-web"), await request.json());
      return HttpResponse.json({ done: true });
    }),
    http.post(api("/auth/verify"), async ({ request }) => {
      const { code } = (await request.json()) as { code: string };
      return code === "481927"
        ? HttpResponse.json(session)
        : HttpResponse.json({ error: "invalid or expired code" }, { status: 400 });
    }),
  );
  const { user, onSignedIn } = show();

  await user.type(screen.getByLabelText("Email address"), "not an address");
  await user.click(screen.getByRole("button", { name: "Continue with email" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("Enter a valid email address");
  expect(asked).toEqual([]);

  await user.clear(screen.getByLabelText("Email address"));
  await user.type(screen.getByLabelText("Email address"), "ada@acme.test");
  await user.click(screen.getByRole("button", { name: "Continue with email" }));
  const code = await screen.findByLabelText("Sign-in code");
  expect(asked).toEqual(["1", { email: "ada@acme.test" }]);

  await user.type(code, "000000{Enter}");
  expect(await screen.findByRole("alert")).toHaveTextContent("This code is wrong or has expired");
  expect(onSignedIn).not.toHaveBeenCalled();
  await user.clear(code);
  await user.type(code, "481927{Enter}");
  await vi.waitFor(() => expect(onSignedIn).toHaveBeenCalledOnce());
  // The development shortcut is not offered by a server without it.
  expect(screen.queryByText(/development server/)).not.toBeInTheDocument();
});

test("an account with two-step verification is asked for one more code", async () => {
  const finished: unknown[] = [];
  server.use(
    http.get(api("/auth/options"), () => HttpResponse.json({ dev_sign_in: false })),
    http.post(api("/auth/email"), () => HttpResponse.json({ done: true })),
    http.post(api("/auth/verify"), () =>
      HttpResponse.json(
        { error: "a second step is needed", second_factor: "ticket-1" },
        { status: 403 },
      ),
    ),
    http.post(api("/auth/second-factor"), async ({ request }) => {
      const body = (await request.json()) as { code: string };
      finished.push(body);
      return body.code === "654321"
        ? HttpResponse.json(session)
        : HttpResponse.json({ error: "invalid or expired code" }, { status: 400 });
    }),
  );
  const { user, onSignedIn } = show();

  await user.type(screen.getByLabelText("Email address"), "ada@acme.test");
  await user.click(screen.getByRole("button", { name: "Continue with email" }));
  await user.type(await screen.findByLabelText("Sign-in code"), "481927{Enter}");

  const second = await screen.findByLabelText("Authenticator or recovery code");
  expect(screen.queryByRole("alert")).toBeNull();
  await user.type(second, "000000{Enter}");
  expect(await screen.findByRole("alert")).toHaveTextContent("This code is wrong or has expired.");
  expect(onSignedIn).not.toHaveBeenCalled();

  await user.clear(second);
  await user.type(second, "654321{Enter}");
  await vi.waitFor(() => expect(onSignedIn).toHaveBeenCalled());
  expect(finished).toEqual([
    { second_factor: "ticket-1", code: "000000" },
    { second_factor: "ticket-1", code: "654321" },
  ]);
});
