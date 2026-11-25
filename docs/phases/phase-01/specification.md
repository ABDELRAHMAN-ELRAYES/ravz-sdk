# Phase 01 — Normative Specification (Pillar 1)

## 1. Identity & Containment (`crates/ravz-doc`)

- **`DocumentId(u128)` & `BlockId(u128)`:** Non-zero 128-bit identifiers serialized as 32-character lowercase hexadecimal strings (`00000000000000000000000000000001`). `0` is strictly reserved (`ID-ZERO-RESERVED`).
- **`ParentId`:** `ParentId::Root` (`null` in JSON) or `ParentId::Block(BlockId)`.
- **Deleted-ID Non-Reuse (`ID-DUPLICATE-BLOCK`):** Retired `BlockId`s are recorded in `Document::deleted_block_ids` (persisted as `deletedBlockIds`) and rejected if ever re-inserted.
- **Single Containment Authority:** `Block.parent_id` and `Block.position` are canonical; `ChildrenIndex` is strictly derived and reconstructed deterministically via `Document::rebuild_indexes()`.
- **Nesting Ceiling (`MAX_NESTING_DEPTH = 32`):** Root blocks have depth `1`. Ancestor chains exceeding `32` fail with `STR-MAX-DEPTH`; loops fail with `STR-CYCLE-DETECTED`.

## 2. Base-62 Fractional Ordering (`ordering.rs`)

- **Alphabet:** `0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz` (`62` ASCII bytes in strict byte order `'0' < '9' < 'A' < 'Z' < 'a' < 'z'`).
- **Constraints (`ORD-001`):** Non-empty, `<= 64` bytes (`MAX_POSITION_KEY_LEN`), ASCII base-62 characters only.
- **Tie-Breaking (`ORD-002`):** Siblings sort deterministically by `(block.position, block.id)`.
- **Key Generation & Localized Rebalancing (`ORD-003`):**
  - Initial child: `"V"` (digit `31`).
  - Generated keys never end with `'0'`, guaranteeing infinite theoretical subdivision.
  - When `PositionKey::between(left, right)` would exceed `64` bytes (e.g., around ~193 consecutive prepends) or encounters external adjacent keys with no gap (`"A"` and `"A0"`, or before `"0"`), `Document::rebalance_children(parent)` reassigns compact, evenly spaced base-62 keys to **only** `parent`'s direct children.

## 3. Built-In Block Definitions (`BlockRegistry`)

Matches [`contracts/schemas/v1/document/builtin-blocks.json`](../../../contracts/schemas/v1/document/builtin-blocks.json) 1-to-1:

| Type ID | Text Capability | Child Constraint | Required Properties | Optional Properties | Default Properties |
| --- | --- | --- | --- | --- | --- |
| `core.paragraph` | `RichText` | `Disallowed` | — | — | `{}` |
| `core.heading` | `RichText` | `Disallowed` | `level: 1 \| 2 \| 3` | — | `{"level": 1}` |
| `core.bullet_list_item` | `RichText` | `OnlyTypes` (lists/text/code/toggle) | — | — | `{}` |
| `core.numbered_list_item` | `RichText` | `OnlyTypes` (lists/text/code/toggle) | — | `start: 1..=u32::MAX` | `{}` |
| `core.todo_item` | `RichText` | `OnlyTypes` (lists/text/code/toggle) | `checked: bool` | — | `{"checked": false}` |
| `core.quote` | `RichText` | `OnlyTypes` (`paragraph`, lists, `code`) | — | — | `{}` |
| `core.callout` | `RichText` | `OnlyTypes` (`paragraph`, lists, `quote`, `code`, media) | `tone: non-empty str` | `icon: str \| null` | `{"tone": "info"}` |
| `core.toggle` | `RichText` | `AnyRegistered` | `collapsed_default: bool` | — | `{"collapsed_default": false}` |
| `core.divider` | `None` | `Disallowed` | — | — | `{}` |
| `core.image` | `None` | `Disallowed` | `alt: str` + (`asset_id` or safe `uri`) | `width > 0`, `height > 0` | `{"alt": ""}` |
| `core.file` | `None` | `Disallowed` | `file_name`, `byte_size >= 0`, `mime` + (`asset_id` or safe `uri`) | — | `{}` |
| `core.code` | `PlainText` | `Disallowed` | `language: str` | — | `{"language": "plain"}` |

## 4. Rich Text, Normalization & Unicode Coordinates (`crates/ravz-doc/src/richtext`)

### 4.1 Segments & Marks
- **Marks:** `Bold`, `Italic`, `Underline`, `Strikethrough`, `InlineCode`, `Link { href, title }`.
- **Canonical Normalization (`TXT-001`):**
  1. Empty `InlineSegment::Text` runs are removed.
  2. `MarkSet` is sorted by `Mark` order with at most one mark per `MarkKind` (applying a new `Link` replaces any prior `Link` on that range).
  3. Adjacent `InlineSegment::Text` runs with identical `MarkSet` are merged.

### 4.2 Coordinate Widths & Boundary Rules

| Segment Variant | Plain-Text Projection | Canonical UTF-8 Width | Platform UTF-16 Width |
| --- | --- | --- | --- |
| `Text { text, .. }` | `text` | `text.len()` bytes | `text.chars().map(char::len_utf16).sum()` |
| `HardBreak` | `"\n"` | `1` byte | `1` code unit |
| `InlineNode { .. }` | `"\u{FFFC}"` | `3` bytes (atomic; mid-bytes invalid) | `1` code unit |

- **UTF-8 ↔ UTF-16 (`TXT-002`, `TXT-003`):** `RichText::utf8_to_utf16` and `RichText::utf16_to_utf8` translate offsets across segments with zero heap allocations, rejecting mid-code-point UTF-8 offsets (`TXT-INVALID-UTF8-BOUNDARY`) and split UTF-16 surrogate pairs (`TXT-INVALID-UTF16-OFFSET`).
- **Extended Grapheme Clusters (`TXT-004`):** UAX #29-aligned pure-`std` scanner handles CRLF, Hangul Jamo, Emoji ZWJ sequences (`👨‍👩‍👧‍👦`), Fitzpatrick skin-tone modifiers, variation selectors (`❤️`), paired Regional Indicator flags (`🇪🇬🇸🇦` -> 2 clusters), and Arabic tashkeel/Quranic combining marks (`\u{064B}`..`\u{065F}`).

## 5. Stable Error Code Catalog

| Error Code | Domain | Trigger Condition |
| --- | --- | --- |
| `ID-ZERO-RESERVED` | Identity | `BlockId(0)` or `DocumentId(0)` constructed or decoded |
| `ID-DUPLICATE-BLOCK` | Identity | Active duplicate `BlockId` or reuse of a deleted `BlockId` |
| `ID-NOT-FOUND` | Identity | Referenced `BlockId` or `after_sibling` does not exist |
| `ID-INVALID-FORMAT` | Identity | Malformed non-hexadecimal or >32-char wire ID string |
| `STR-MISSING-PARENT` | Structure | `parent_id` references a missing `BlockId` |
| `STR-CYCLE-DETECTED` | Structure | Self-parenting or ancestor cycle on move/validation |
| `STR-MAX-DEPTH` | Structure | Block or moved subtree exceeds `MAX_NESTING_DEPTH` (`32`) |
| `STR-INDEX-PARITY` | Structure | Derived `children_by_parent` diverges from canonical `blocks` |
| `STR-INCOMPATIBLE-MERGE` | Structure | Non-sibling, non-adjacent, or capability-incompatible block merge |
| `ORD-INVALID-KEY` | Ordering | Empty, `> 64`-byte, or non-base62 `PositionKey` |
| `SCH-UNKNOWN-BLOCK-TYPE` | Schema | Unregistered `BlockTypeId` |
| `SCH-CHILDREN-DISALLOWED` | Schema | Child placed under a `ChildConstraint::Disallowed` parent |
| `SCH-INVALID-CHILD-TYPE` | Schema | Child type not listed in parent's `ChildConstraint::OnlyTypes` |
| `SCH-INVALID-PROPERTY` | Schema | Missing, unknown, or out-of-range block property |
| `SCH-TEXT-CAPABILITY` | Schema | Text on `TextCapability::None` or marks/nodes on `PlainText` |
| `SCH-CONVERSION-DISALLOWED` | Schema | Disallowed `change_block_type` transition |
| `TXT-INVALID-UTF8-BOUNDARY` | Rich Text | Byte offset out of bounds or mid-UTF-8 scalar / mid-`InlineNode` |
| `TXT-INVALID-UTF16-OFFSET` | Rich Text | UTF-16 offset out of bounds or mid-surrogate pair |
| `TXT-RANGE-OUT-OF-BOUNDS` | Rich Text | `start > end` or `end > len_utf8()` |
| `TXT-GRAPHEME-BOUNDARY` | Rich Text | Offset splits an extended grapheme cluster |
| `TXT-UNSAFE-URL` | Rich Text | Empty, control-char, or disallowed URL scheme (`javascript:`, `vbscript:`, `data:`) |
| `TXT-INVALID-INLINE-NODE` | Rich Text | Empty `InlineNode` kind |
| `TXT-PLAIN-TEXT-VIOLATION` | Rich Text | Marks or inline nodes in plain-text validation |
| `SER-LIMIT-EXCEEDED` | Serialization | Exceeded `max_payload_bytes`, `max_blocks`, `max_json_depth`, or `max_block_text_bytes` |
| `SER-UNSUPPORTED-VERSION` | Serialization | `schemaVersion == 0`, future version, or missing migration step |
| `SER-MALFORMED-JSON` | Serialization | Syntax, escape, unpaired surrogate, duplicate key, or envelope type error |
