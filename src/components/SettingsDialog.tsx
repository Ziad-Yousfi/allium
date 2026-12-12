import { useEffect, useState } from "react";
import type { Settings } from "../lib/types";
import { THEMES } from "../lib/themes";

interface Props {
  settings: Settings;
  models: string[];
  onClose: () => void;
  onSave: (settings: Settings) => void;
  onTheme: (theme: string) => void;
}

export default function SettingsDialog({ settings, models, onClose, onSave, onTheme }: Props) {
  const [form, setForm] = useState<Settings>(settings);
  const [visible, setVisible] = useState(false);

  useEffect(() => {
    setForm(settings);
  }, [settings]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  function pickTheme(id: string) {
    setForm((prev) => ({ ...prev, theme: id }));
    onTheme(id);
  }

  return (
    <div className="overlay" onMouseDown={onClose}>
      <div className="dialog" onMouseDown={(event) => event.stopPropagation()}>
        <header>
          <h3>Paramètres</h3>
          <button className="ghost-btn" onClick={onClose}>
            Fermer
          </button>
        </header>

        <div className="field">
          <span className="field-label">Couleur de l'application</span>
          <div className="themes">
            {THEMES.map((theme) => (
              <button
                key={theme.id}
                className={`theme-swatch${form.theme === theme.id ? " active" : ""}`}
                onClick={() => pickTheme(theme.id)}
                title={theme.label}
              >
                <span className="swatch-dot" style={{ background: theme.color }} />
                {theme.label}
              </button>
            ))}
          </div>
        </div>

        <label>
          <span>Adresse du serveur</span>
          <input
            value={form.base_url}
            onChange={(event) => setForm({ ...form, base_url: event.target.value })}
            placeholder="http://192.168.1.10:8080/v1"
            spellCheck={false}
          />
        </label>

        <label>
          <span>Clé API</span>
          <div className="secret">
            <input
              type={visible ? "text" : "password"}
              value={form.api_key}
              onChange={(event) => setForm({ ...form, api_key: event.target.value })}
              placeholder="Colle ta clé ici"
              spellCheck={false}
              autoComplete="off"
            />
            <button className="ghost-btn" onClick={() => setVisible((v) => !v)}>
              {visible ? "Masquer" : "Voir"}
            </button>
          </div>
        </label>

        <label>
          <span>Modèle par défaut</span>
          <select
            value={form.model}
            onChange={(event) => setForm({ ...form, model: event.target.value })}
          >
            {Array.from(new Set([form.model, ...models])).filter(Boolean).map((model) => (
              <option key={model} value={model}>
                {model}
              </option>
            ))}
          </select>
        </label>

        <p className="dialog-note">
          Le serveur, la clé et l'historique restent sur cet ordinateur. Les réglages sont dans
          <code> %APPDATA%\Allium </code>, hors du dossier du projet.
        </p>

        <footer>
          <button className="btn ghost" onClick={onClose}>
            Annuler
          </button>
          <button className="btn primary" onClick={() => onSave(form)}>
            Enregistrer
          </button>
        </footer>
      </div>
    </div>
  );
}
