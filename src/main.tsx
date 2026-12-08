import { StrictMode, useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import "./settings/settings.css";
import HudApp from "./hud/HudApp";
import SettingsApp from "./settings/SettingsApp";

function route() {
  return window.location.hash === "#/hud" ? <HudApp /> : <SettingsApp />;
}

function Router() {
  const [view, setView] = useState(route);
  useEffect(() => {
    const onHash = () => setView(route());
    window.addEventListener("hashchange", onHash);
    return () => window.removeEventListener("hashchange", onHash);
  }, []);
  return view;
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Router />
  </StrictMode>
);
