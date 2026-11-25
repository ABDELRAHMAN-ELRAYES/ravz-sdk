# SYS-ADR-002: SDK Scope Excludes Persistence, Auth, Sync, and v1 Collaboration

- **Status:** Accepted
- **Scope:** System-Wide

## Context

`ravz-sdk` serves Tally first and external third-party applications thereafter. Every host application has its own storage engine (SQLite, CoreData, Room, encrypted files), authentication stack, workspace model, and cloud synchronization protocol.

## Decision

1. **Serialization is SDK-owned; storage is host-owned:** `ravz-sdk` exports and imports deterministic, versioned JSON document snapshots (`codec`) and emits granular change notifications, but never touches disk, databases, or network sockets.
2. **v1 excludes real-time collaboration / CRDTs:** Multi-user sync is out of scope for the initial SDK release, while stable 128-bit `BlockId`s, non-reused deleted IDs, and base-62 fractional `PositionKey`s keep future collaboration seams clean.

## Consequences

- **Positive:** Zero coupling to Tally or any backend; core crates forbid `std::fs` and `std::net` at CI time.
- **Negative:** Host applications must subscribe to change events and persist serialized snapshots themselves.

## When to Revisit

Only if product scope explicitly introduces an optional companion sync module outside `crates/*`.
