import { useEffect, useState } from "react";
import type { Settings, UpdateInfo } from "../lib/types";
import { THEMES } from "../lib/themes";
import { api } from "../lib/api";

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
  const [version, setVersion] = useState("");
  const [update, setUpdate] = useState<UpdateInfo | null>(null);
  const [checking, setChecking] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [updateMsg, setUpdateMsg] = useState<{ text: string; kind: "ok" | "bad" } | null>(null);

  useEffect(() => {
    let alive = true;
    api
      .version()
      .then((value) => {
        if (alive) setVersion(value);
      })
      .catch(() => undefined);
    return () => {
      alive = false;
    };
  }, []);

  const clean = (err: unknown) => String(err).replace(/^Error:\s*/, "");

  async function checkUpdate() {
    setChecking(true);
    setUpdate(null);
    setUpdateMsg(null);
    try {
      const info = await api.checkUpdate();
      setUpdate(info);
      if (info.current) setVersion(info.current);
      if (!info.available) {
        setUpdateMsg({ text: `Allium est à jour (version ${info.current}).`, kind: "ok" });
      }
    } catch (err) {
      setUpdateMsg({ text: clean(err), kind: "bad" });
    } finally {
      setChecking(false);
    }
  }

  async function installUpdate() {
    if (!update) return;
    setInstalling(true);
    setUpdateMsg(null);
    try {
      await api.installUpdate(update.asset_url);
      setUpdateMsg({
        text: "Téléchargement terminé. L'installateur démarre et Allium va se fermer.",
        kind: "ok",
      });
    } catch (err) {
      setUpdateMsg({ text: clean(err), kind: "bad" });
    } finally {
      setInstalling(false);
    }
  }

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

        <div className="field">
          <span className="field-label">Mise à jour</span>
          <div className="update-row">
            <span className="update-version">Version {version || "—"}</span>
            <button className="btn ghost" onClick={checkUpdate} disabled={checking}>
              {checking ? "Vérification…" : "Vérifier"}
            </button>
          </div>
          {updateMsg && <p className={`update-msg ${updateMsg.kind}`}>{updateMsg.text}</p>}
          {update?.available && (
            <button className="btn primary" onClick={installUpdate} disabled={installing}>
              {installing
                ? "Téléchargement…"
                : `Mettre à jour vers ${update.latest}`}
            </button>
          )}
        </div>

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
