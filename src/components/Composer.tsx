import { useEffect, useRef } from "react";

interface Props {
  value: string;
  onChange: (value: string) => void;
  onSend: () => void;
  onStop: () => void;
  busy: boolean;
  disabled: boolean;
  status: string;
}

export default function Composer({ value, onChange, onSend, onStop, busy, disabled, status }: Props) {
  const ref = useRef<HTMLTextAreaElement>(null);

  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = `${Math.min(el.scrollHeight, 220)}px`;
  }, [value]);

  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "/" && document.activeElement !== el) {
        const target = document.activeElement as HTMLElement | null;
        if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA")) return;
        event.preventDefault();
        el.focus();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  function keyDown(event: React.KeyboardEvent<HTMLTextAreaElement>) {
    if (event.key === "Enter" && !event.shiftKey) {
      event.preventDefault();
      onSend();
    }
  }

  return (
    <div className="composer-wrap">
      <div className={`composer${disabled ? " is-disabled" : ""}`}>
        <textarea
          ref={ref}
          rows={1}
          value={value}
          placeholder={disabled ? "Choisis un modèle disponible…" : "Écris ton message…"}
          onChange={(event) => onChange(event.target.value)}
          onKeyDown={keyDown}
          spellCheck={false}
        />
        {busy ? (
          <button className="round-btn stop" onClick={onStop} title="Arrêter la génération">
            <span className="square" />
          </button>
        ) : (
          <button
            className="round-btn send"
            onClick={onSend}
            disabled={disabled || !value.trim()}
            title="Envoyer (Entrée)"
          >
            <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round">
              <path d="M12 19V5" />
              <path d="m5 12 7-7 7 7" />
            </svg>
          </button>
        )}
      </div>
      <div className="composer-foot">
        <span className="status">{status}</span>
        <span className="hint">
          <kbd>Entrée</kbd> envoyer · <kbd>Maj</kbd>+<kbd>Entrée</kbd> nouvelle ligne
        </span>
      </div>
    </div>
  );
}
