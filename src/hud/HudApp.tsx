import { useEffect, useRef, useState } from "react";
import "./hud.css";

type HudResult = {
  source: string;
  translation: string;
  from_diary: boolean;
  ok: boolean;
  message: string | null;
};

type State =
  | { kind: "loading" }
  | { kind: "result"; data: HudResult }
  | { kind: "error"; message: string; source: string };

let { invoke } = (window as any).__TAURI_INTERNALS__
  ? { invoke: (window as any).__TAURI_INTERNALS__.invoke }
  : { invoke: () => Promise.reject(new Error("not in tauri")) };

/** The HUD follows the macOS system theme: Tauri provides theme()/onThemeChanged.
 * The theme is applied via the data-theme attribute on the root; tokens live in hud.css. */
function useSystemTheme() {
  useEffect(() => {
    if (!(window as any).__TAURI_INTERNALS__) return;
    let unlisten: (() => void) | undefined;
    const apply = (theme: string | null) => {
      if (theme === "light" || theme === "dark") {
        document.documentElement.dataset.theme = theme;
      }
    };
    const setup = import("@tauri-apps/api/window").then(({ getCurrentWindow }) => {
      const win = getCurrentWindow();
      return Promise.all([win.theme(), win.onThemeChanged((e) => apply(e.payload))]).then(
        ([theme, unlistenFn]) => {
          apply(theme);
          unlisten = unlistenFn as () => void;
        }
      );
    });
    setup.catch(() => {});
    return () => {
      unlisten?.();
    };
  }, []);
}

/** The HUD: just the translation and a button at the bottom. The
 * window stretches to the card's content: we measure the card and call resize_hud,
 * Rust clamps the size to the design limits. */
export default function HudApp() {
  useSystemTheme();
  const [state, setState] = useState<State>({ kind: "loading" });
  const cardRef = useRef<HTMLDivElement>(null);

  // The window fits the card (+24px margin for the shadow on each side).
  useEffect(() => {
    const card = cardRef.current;
    if (!card) return;
    let lastW = -1;
    let lastH = -1;
    const report = () => {
      const rect = card.getBoundingClientRect();
      const w = Math.round(rect.width) + 48;
      const h = Math.round(rect.height) + 48;
      if (Math.abs(w - lastW) < 1 && Math.abs(h - lastH) < 1) return;
      lastW = w;
      lastH = h;
      invoke("resize_hud", { width: w, height: h }).catch(() => {});
    };
    const observer = new ResizeObserver(report);
    observer.observe(card);
    report();
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    let unlistenFns: Array<() => void> = [];
    const listen = (window as any).__TAURI_INTERNALS__
      ? import("@tauri-apps/api/event")
      : Promise.resolve({ listen: async () => () => {} });

    listen.then(({ listen }) =>
      Promise.all([
        listen("hud://clear", () => setState({ kind: "loading" })),
        listen("hud://result", (event: { payload: HudResult }) => {
          const d = event.payload;
          if (d.ok) {
            setState({ kind: "result", data: d });
          } else {
            setState({
              kind: "error",
              message: d.message ?? "Translation failed",
              source: d.source,
            });
          }
        }),
      ]).then((unlisteners) => {
        unlistenFns = unlisteners.map((u) => u as () => void);
      })
    );
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") invoke("hide_hud").catch(() => {});
    };
    window.addEventListener("keydown", onKey);
    return () => {
      unlistenFns.forEach((u) => u());
      window.removeEventListener("keydown", onKey);
    };
  }, []);

  const retranslate = (source: string) => {
    setState({ kind: "loading" });
    invoke("retranslate", { text: source })
      .catch(() => {
        setState({
          kind: "error",
          message: "Translation failed",
          source,
        });
      });
  };

  if (state.kind === "loading") {
    return (
      <div ref={cardRef} className="hud-card" role="status" aria-label="Translation">
        <span className="hud-spinner" aria-hidden />
      </div>
    );
  }

  const source = state.kind === "result" ? state.data.source : state.source;
  const text = state.kind === "result" ? state.data.translation : state.message;
  const fromDiary = state.kind === "result" && state.data.from_diary;

  return (
    <div ref={cardRef} className="hud-card" role="menu" aria-label="Translation">
      {fromDiary && <div className="hud-badge">from diary</div>}
      <div
        className={state.kind === "error" ? "hud-translation hud-error" : "hud-translation"}
      >
        {text}
      </div>
      <button
        type="button"
        role="menuitem"
        className="hud-button"
        onClick={() => retranslate(source)}
      >
        {state.kind === "result" ? "Ask LLM again" : "Retry"}
      </button>
    </div>
  );
}
