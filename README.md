# leng

A hotkey translator with memory for macOS. Select text anywhere, double-press ⌘C (or ⌃C), and a small glass panel pops up above the app with the translation. Every translation is stored in a local SQLite diary, so repeats come back instantly without an LLM round-trip.

**Status:** the translator core (MVP-1) is in daily use. Translation currently works one direction only: **English → Russian**, tuned for IT texts (chats, commits, code comments).

## How it works

1. A global hotkey monitor catches a double press of ⌘C / ⌃C.
2. The selected fragment is read from the active app via the Accessibility API; if that fails, the clipboard is used (emulate copy, read, restore).
3. The fragment is looked up in the diary — a hit is shown instantly and marked `from diary`; a miss goes to the LLM (one request, fragment + fixed system prompt).
4. The result is shown in a floating panel; the translation is written to the diary.

If the LLM is unreachable or the rate limit bites, the panel shows the error with a retry button.

## Configuration

The settings window (tray icon → Settings) keeps three fields: LLM base URL, API key, model. Any OpenAI-compatible endpoint on `/v1/chat/completions` works. Defaults: `https://ollama.com`, empty key, `gpt-oss:20b`. For a fully local setup point the URL at a local Ollama (`http://localhost:11434`) and nothing leaves the machine except the fragment you translate.

macOS asks for two permissions on first launch: Accessibility (selection capture) and Input Monitoring (the global hotkey monitors).

## Build and run

Prerequisites: Rust, Node.js (see the versions Tauri 2 requires), macOS.

```sh
npm install
cargo test            # run from src-tauri/
npm run tauri dev     # development
npm run tauri build   # production bundle
```

## Project layout

```text
src/                     React webviews: hud/ (translation panel), settings/ (settings window)
src-tauri/src/core/      business logic: llm, translate (diary-first flow), diary, settings
src-tauri/src/platform/  macOS platform layer: capture, hotkey, hud panel, permissions, tray, clipboard guard
docs/architecture.md     how the system is put together and why
```

## Privacy

Only the selected fragment plus a fixed system prompt leaves the machine, to the LLM endpoint of your choice. The diary and settings live in one SQLite file at `~/Library/Application Support/leng/leng.db`. No accounts, no telemetry, no servers.

## Roadmap

- Daily Telegram lesson built from the diary (cards, repeats) — planned.
- Configurable translation direction and language pairs beyond English → Russian — planned.
