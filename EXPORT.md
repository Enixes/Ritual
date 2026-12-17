# Windows capture archive export

**On a Mac**, open **Writing settings → Reveal in Finder** and copy your notes folder. Include `Attachments/Ritual/` for pointer clippings and the hidden `.ritual/history/` folder for earlier versions. See the [Mac guide](docs/guide.md) for how Ritual stores your writing.

## Export from Windows

1. In the [Windows compatibility app](WINDOWS_HANDOFF.md), open **Settings → Export your data → Export…**.
2. Choose an existing parent folder outside both the encrypted archive and your Markdown vault.
3. Ritual creates a new `ritual-export-<timestamp>` folder and shows its path when the export finishes. Each export gets its own folder.

> [!IMPORTANT]
> **The export is plaintext.** Anyone with access to the folder can read screenshots, extracted text, notes, window titles and annotations. Check the destination before sharing or syncing it.

## Read the files

```text
ritual-export-<timestamp>/
  manifest.json
  records/<id>.json
  media/<id>.png
  derivatives/<id>-uia_text.json
  derivatives/<id>-ocr_text.json
  notes/<vault-relative-path>.md
```

To follow a link such as `[[ritual:capture:<id>]]`, look up the same ID in `records/` and `media/`. The screenshot is a standard PNG. The two text files under `derivatives/` are optional. Regions omit full-window accessibility text, and OCR may still be running when you export.

The `notes/` folder preserves the relative paths and contents of UTF-8 `.md` files from the selected vault. It stays empty if you have no vault selected. Copy the original vault separately to keep attachments, hidden Ritual history and other files. The export omits the search index, settings and archive key.

## Schema 1 reference

The [exporter](src-tauri/src/export.rs) writes `manifest.json` last. It records `format` (`ritual-export`), `schema_version` (`1`), `created_at` (UTC, RFC 3339), `capture_count` and `encryption` (`none; user-requested plaintext export`).

Each [capture record](src-tauri/src/model.rs) is a UTF-8 JSON object.

| Fields                                      | Meaning                                                                              |
| ------------------------------------------- | ------------------------------------------------------------------------------------ |
| `schema_version`, `id`, `created_with`      | Schema number, UUIDv7 capture ID and Ritual version                                  |
| `captured_at`, `timezone`                   | RFC 3339 timestamp with local offset and the offset string                           |
| `application`, `executable`, `window_title` | Foreground app and window                                                            |
| `capture_type`, `bounds`                    | `window` or `region` and an object with `x`, `y`, `width`, `height` in screen pixels |
| `mime`, `plaintext_sha256`                  | `image/png` and the hex SHA-256 digest of the PNG bytes                              |
| `annotation`, `linked_note`                 | Annotation text and a vault-relative path or `null`                                  |

Each derivative JSON includes `schema_version`, `capture_id`, `kind` (`uia_text` or `ocr_text`), `extractor`, `extractor_version`, `created_at` and `text`.

## Check a screenshot

From the export folder in PowerShell, replace `<id>` with a record’s filename stem. A result of `True` means the PNG matches its recorded digest.

```powershell
$captureId = '<id>'
$record = Get-Content -Raw -Encoding UTF8 -LiteralPath "records/$captureId.json" | ConvertFrom-Json
$png = Get-FileHash -Algorithm SHA256 -LiteralPath "media/$captureId.png"
$png.Hash -eq $record.plaintext_sha256
```
