# ADR 0003: MessagePack with named fields, zstd with a trained dictionary

**Status:** accepted

## Context
Frames are small and frequent; old clients must keep working when fields are added.

## Decision
`rmp-serde` with named fields (additive changes use `#[serde(default)]`), a 1-byte frame header (zstd / dictionary / JSON flags), payloads < 96 bytes sent uncompressed. A dictionary trained on seed-shaped traffic is embedded in every build (`cargo run -p protocol --example train_dict`): 70% smaller frames in the sample. JSON debug mode behind `Codec::json_debug`. `PROTOCOL_VERSION` is bumped only for breaking changes; insta snapshots plus an old-client/new-server test guard compatibility.

## Alternatives considered
Protobuf (schema tooling but heavier for dynamic field maps); bincode (not self-describing).

## Consequences
Client and server must ship the same dictionary; changing it is a protocol event.
