# Ritual export format, schema 1

The Windows compatibility app supports this archive format. Export is initiated in Settings. The destination must be a new folder. Exports are intentionally **plaintext** so they are readable without Ritual.

```text
ritual-export-<timestamp>/
  manifest.json
  records/<id>.json
  media/<id>.png
  derivatives/<id>-uia_text.json
  derivatives/<id>-ocr_text.json
  notes/<vault-relative-path>.md
```

`manifest.json` has `format: "ritual-export"`, `schema_version: 1`, `created_at` (RFC 3339 UTC), `capture_count`, and `encryption: "none; user-requested plaintext export"`.

Each record is a UTF-8 JSON `CaptureRecord` with:

- `schema_version` (integer, currently 1), `id` (UUIDv7), `captured_at` (RFC 3339 with local offset), and `timezone` (offset string).
- `application`, `executable`, `window_title` from the foreground window.
- `capture_type` (`window` or `region`), `bounds` (`x`, `y`, `width`, `height` in screen pixels), `mime` (`image/png`), and `plaintext_sha256` (hex SHA-256 of the PNG).
- `annotation`, `linked_note` (vault-relative path or null), and `created_with` (Ritual version).

The PNG has the same ID as its record. Each derivative JSON has `schema_version`, `capture_id`, `kind` (`uia_text` or `ocr_text`), `extractor`, `extractor_version`, `created_at`, and `text`. The `uia_text` kind is the accessibility-text slot retained for export compatibility; its `extractor` identifies Windows UI Automation. Notes preserve their relative paths and bytes as Markdown content.

To verify a screenshot, calculate SHA-256 over `media/<id>.png` and compare it with `plaintext_sha256`. A record can be understood without the search index. The search index is never exported because it is derived from records and notes.
