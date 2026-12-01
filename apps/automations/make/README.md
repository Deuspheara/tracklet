# Tracklet for Make

The custom app as data (`src/app.mjs`) and a script that writes it to Make (`src/upload.mjs`, over
`@makehq/sdk` 1.8.1). Hosted server only. Nothing here is Make runtime code; the IML expressions are
evaluated by Make.

- **Connection**: OAuth 2 with PKCE written out (`S256`, a verifier of two UUIDs: the server wants 43
  to 128 characters), rotating refresh tokens; the client id and secret come from the connection's
  common data (`common.clientId`, `common.clientSecret`), never from a file.
- **Instant triggers** (dedicated attached webhooks): Watch Issues, Watch Comments, Watch Projects, each
  choosing new ones and/or changes, with team, status and "only when the status changes".
- **Actions**: Create, Update, Change the Status of, Get an Issue; Add a Comment; Create and Update a
  Project. **Searches**: Search Issues, Search Projects (a Limit, as Make's review asks; the API has no
  paging, at most 200). **Universal**: Make an API Call.

No HMAC check of a delivery is possible in Make (the receiver exposes no raw body); the webhook URL is
the secret.

## Check

```
npm test                                  # shapes, the described API, the upload sequence
node src/upload.mjs                       # dry run: an in-memory stand-in, nothing is sent
node src/dump.mjs /tmp/tracklet-make      # the sections as files, for the editor schemas' validator
```

The sections were also checked with Make's own editor schemas
(`integromat/make-apps-skill`, `references/editor-schemas`): 89 files, one warning that the schema
documents as a limitation (an IML expression where an object is expected).

## Publish (the owner's)

1. `server --oauth-client Make https://www.make.com/oauth/cb/app` on the hosted server (id and secret
   shown once).
2. A Make API key with `sdk-apps:read` and `sdk-apps:write`; `npm install --no-save @makehq/sdk@1.8.1`.
3. `MAKE_API_KEY=… MAKE_ZONE=eu1.make.com node src/upload.mjs --live --audience … --connection-type …
   --webhook-type … --type-ids action=…,search=…,instant=…,universal=…` (the values are the account's;
   the script guesses none). It creates a **private** app, checks it is private, writes every section
   and reads each back. It retries and rolls back nothing, and publishes nothing.
4. In Make: set the connection's common data to the client id and secret, bind each webhook to the
   connection and each Watch module to its webhook, add the icon, run each module in a scenario.
5. Submit the app for review (Make's prerequisites: a universal module, error handling in the base and
   connection, sanitized logs, a Limit on searches, test scenarios without personal data).
