# 0015: Attachments

Status: accepted

## Decision
Files live in the S3-compatible store; clients move them through the server with signed links.

- `POST /api/attachments/presign` (bearer token, write scope): body `{workspace, issue_id, filename, size, content_type}`.
  Authorised by team membership on the issue (non-members get 404, like missing issues). Limits: 1 byte to 25 MB (413),
  content-type allow-list (415; no HTML or SVG). Returns an upload link (10 min) and `s3_key =
  attachments/{ws}/{issue}/{uuidv7}-{sanitised filename}`.
- The client PUTs the bytes to the link (`PUT /api/attachments/upload`), which stores them only if size and content
  type are the announced ones. It then inserts the `Attachment` row through normal sync (`creator_id` must be the
  actor, existing rule in `sync_server/authz.rs`). The row appears only after the upload succeeded, so rows never
  point at missing objects; until then the UI shows a local pending card with progress, failure and retry.
- `GET /api/attachments/{id}/url`: a download link (5 min), authorised from the synced row by group membership. The
  `s3_key` must start with `attachments/{ws}/{issue}/`, so a forged row cannot be used to read other objects. The link
  (`GET /api/attachments/{id}/content`) streams the object as a file (`nosniff`, `sandbox`, `attachment`).

## Signed links (amended: they replace presigned object-store URLs)
A presigned object-store URL works until it expires, whatever happens to the token that asked for it. The links now
point at the server and name that token; every use looks it up again and repeats the access check, so revocation,
sign-out and leaving the team close them at once. The HMAC key is the token's stored hash: no shared secret, any
replica can verify. A link needs no `Authorization` header, so existing clients are unchanged. Cost: attachment
bytes pass through the server (uploads are held in memory, at most 25 MB each; downloads are streamed). Bootstrap
snapshots still use presigned URLs (`snapshots.rs`, 15 min).

## Desktop
`attach.rs`: drop (`ExternalPaths` on the detail and on the editors), paste (`RichEvent::PasteImage` / `DropFiles`),
paperclip file dialog. Images preview inline (max 440x320, 8 radius) from an in-memory map plus
`<cache>/tracklet/attachments/<id>` on disk. Click opens in the default viewer with `open -g` (no focus steal; never
called in captures). Fixtures use bundled bytes for keys `fixtures/*`. Dropping on the comment composer attaches to the
issue (the model has no comment-level attachment).

## Known limits
The content type is the one the client declares; the bytes are not inspected. Deleting a row leaves the object (a GC sweep of
unreferenced keys is future work). Previews of HEIC are not decoded.
