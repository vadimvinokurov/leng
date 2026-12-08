import { useEffect, useState } from "react";
import { Button, Checkbox, Input } from "glisse";
import "glisse/styles.css";
import { invoke } from "@tauri-apps/api/core";
import {
  disable,
  enable,
  isEnabled,
} from "@tauri-apps/plugin-autostart";

type AppSettings = {
  llm_base_url: string;
  llm_api_key: string;
  llm_model: string;
};

const empty: AppSettings = {
  llm_base_url: "",
  llm_api_key: "",
  llm_model: "",
};

export default function SettingsApp() {
  const [settings, setSettings] = useState<AppSettings>(empty);
  const [autostart, setAutostart] = useState(false);
  const [saved, setSaved] = useState(false);

  useEffect(() => {
    invoke<AppSettings>("get_settings")
      .then(setSettings)
      .catch(() => {});
    isEnabled()
      .then(setAutostart)
      .catch(() => {});
  }, []);

  const field = (key: keyof AppSettings, label: string, type = "text") => (
    <label className="settings-field">
      <span>{label}</span>
      <Input
        type={type}
        value={settings[key]}
        onValueChange={(value) => setSettings({ ...settings, [key]: value })}
      />
    </label>
  );

  const save = async () => {
    try {
      await invoke("save_settings", { settings });
      setSaved(true);
      setTimeout(() => setSaved(false), 2000);
    } catch (e) {
      setSettings({ ...empty });
      alert(String(e));
    }
  };

  const toggleAutostart = async (v: boolean) => {
    try {
      v ? await enable() : await disable();
      setAutostart(v);
    } catch {
      /* the settings window keeps working even when autostart is unavailable */
    }
  };

  return (
    <div className="settings">
      <h1>leng — settings</h1>
        <h2 className="settings-hint">Translation — double-press ⌘C or ⌃C</h2>
      {field("llm_base_url", "LLM URL")}
      {field("llm_api_key", "API key", "password")}
      {field("llm_model", "Model")}
      <label className="settings-field settings-row">
        <Checkbox checked={autostart} onCheckedChange={toggleAutostart} />
        <span>Launch at login</span>
      </label>
      <div className="settings-row">
        <Button onClick={save}>{saved ? "Saved" : "Save"}</Button>
      </div>
    </div>
  );
}
