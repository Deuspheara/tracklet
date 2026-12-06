// An example Cloudflare Email Worker that hands each mail to Tracklet (deploy/README.md, "Issues
// from email"). Not run yet: check it against your account before relying on it.
//
// Settings of the Worker (secrets in Cloudflare, never in this file):
//   TRACKLET_URL      https://tracklet.example/webhooks/inbound-mail
//   INBOUND_SECRET    the same value as INBOUND_MAIL_SECRET on the server
export default {
  async email(message, env) {
    const raw = new Uint8Array(await new Response(message.raw).arrayBuffer());
    const timestamp = String(Math.floor(Date.now() / 1000));
    const recipient = message.to;
    const key = await crypto.subtle.importKey(
      "raw",
      new TextEncoder().encode(env.INBOUND_SECRET),
      { name: "HMAC", hash: "SHA-256" },
      false,
      ["sign"],
    );
    const head = new TextEncoder().encode(`${timestamp}.${recipient}.`);
    const signed = new Uint8Array(head.length + raw.length);
    signed.set(head);
    signed.set(raw, head.length);
    const mac = new Uint8Array(await crypto.subtle.sign("HMAC", key, signed));
    const signature = [...mac].map((b) => b.toString(16).padStart(2, "0")).join("");
    const answer = await fetch(env.TRACKLET_URL, {
      method: "POST",
      headers: {
        "content-type": "message/rfc822",
        "x-tracklet-timestamp": timestamp,
        "x-tracklet-recipient": recipient,
        "x-tracklet-signature": signature,
      },
      body: raw,
    });
    // A refusal is never sent back to the sender; a server error is retried by Cloudflare.
    if (answer.status >= 500) {
      throw new Error(`Tracklet answered ${answer.status}`);
    }
  },
};
