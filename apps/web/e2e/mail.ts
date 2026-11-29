/** The development mail catcher that `just up` starts. */
import { type APIRequestContext, expect } from "@playwright/test";

const MAIL = "http://127.0.0.1:8025/api/v1";

/** The text of the latest mail to `address`, once it has `wanted` in it. */
export async function mailTo(request: APIRequestContext, address: string, wanted: RegExp) {
  let found = "";
  await expect
    .poll(async () => {
      const list = await (await request.get(`${MAIL}/search?query=to:${address}`)).json();
      const id = list.messages?.[0]?.ID;
      if (!id) return null;
      const mail = await (await request.get(`${MAIL}/message/${id}`)).json();
      found = wanted.exec(mail.Text)?.[1] ?? "";
      return found || null;
    })
    .not.toBeNull();
  return found;
}
