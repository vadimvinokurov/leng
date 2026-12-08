# Architecture

leng is a single Tauri 2 desktop application with the logic in a Rust core and React webviews only for the two visible surfaces (HUD panel, settings window). Translation currently supports one direction: English → Russian, encoded in the fixed system prompt (`core/llm.rs`).

## Stack

| Layer | Technology |
|---|---|
| Shell | Tauri 2 (multiwindow, tray, global events), autostart plugin |
| Core | Rust: tokio, reqwest, serde |
| Capture | AX API (`accessibility` crate), fallback via the clipboard (`enigo`, `arboard`) |
| HUD window | `tauri-nspanel` — a borderless always-on-top panel without focus stealing |
| UI | React + glisse (both webviews hold only view code) |
| Storage | SQLite (rusqlite, WAL) — one file, no ORM |

Why Tauri: a non-focusable always-on-top HUD, tray, multiwindow, and a ~10 MB bundle; the fragile parts (selection capture, clipboard control) live in Rust. Electron adds weight, SwiftUI would tie the code to macOS.

## Module map

```text
src-tauri/src/core/       business logic, no platform calls
  llm.rs                  OpenAI-compatible client: POST {base}/v1/chat/completions, 30 s timeout
  translate.rs            diary-first flow: diary hit → instant answer; miss → LLM
  flow.rs                 the full trigger flow: capture → diary-first → LLM, silent exit on empty selection
  diary.rs                SQLite: entries table, migrations in code
  settings.rs             settings (key/value rows in the same SQLite file)
  press.rs                key press mechanics of the double-press trigger
src-tauri/src/platform/   macOS platform layer, interfaces over AX/CG/AppKit
  capture.rs              AX path: system-wide → focused element → selected text
  clipboard_guard.rs      clipboard fallback: emulate copy, read, restore the old buffer
  hotkey.rs               global keyDown monitors; double ⌘C / ⌃C within a window counts
  hud.rs                  NSPanel setup, resize clamped to design limits, main-thread only ops
  permissions.rs          Accessibility + Input Monitoring prompts at startup
  app_state.rs            shared state (diary, provider), provider from settings
  commands.rs             Tauri commands: hide_hud, retranslate, resize_hud
  settings_commands.rs    get_settings / save_settings
src/                      React views: hud/HudApp.tsx, settings/SettingsApp.tsx
```

## Translation flow

```text
double ⌘C/⌃C → capture (AX, fallback clipboard) → translate_fragment:
  diary.latest_for(fragment) → hit: answer instantly, from_diary = true
  miss → provider.translate(fragment) → result
→ entry inserted into the diary (every request, no dedup)
→ HUD panel shows result above the reading window, Escape hides it
```

The HUD panel follows the system theme; its window is resized to the rendered card's content, clamped by Rust to design limits.

## Data

One SQLite file: `~/Library/Application Support/leng/leng.db`, WAL mode.

- `entries` — `id, source, translation, created_at, provider`. The diary is the only cache: one request — one row.
- `settings` — `key, value`: `llm_base_url`, `llm_api_key`, `llm_model`. No data outside these two tables; backup is a file copy.

## Privacy

Only the fragment plus the fixed system prompt is sent to the LLM endpoint; nothing else leaves the machine. The API key is sent as a bearer header only when non-empty. The diary and settings stay on the user's disk; there are no servers or telemetry.
