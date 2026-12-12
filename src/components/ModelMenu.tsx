import { useEffect, useRef, useState } from "react";

interface Props {
  models: string[];
  value: string;
  onChange: (model: string) => void;
}

export default function ModelMenu({ models, value, onChange }: Props) {
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const onClick = (event: MouseEvent) => {
      if (box.current && !box.current.contains(event.target as Node)) setOpen(false);
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpen(false);
    };
    document.addEventListener("mousedown", onClick);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onClick);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);

  return (
    <div className="model-menu" ref={box}>
      <button className={`chip${open ? " open" : ""}`} onClick={() => setOpen((v) => !v)}>
        <span className="dot online" />
        <span className="chip-text">{value || "Modèle"}</span>
        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round">
          <path d="m6 9 6 6 6-6" />
        </svg>
      </button>
      {open && (
        <div className="menu">
          <div className="menu-label">Modèle du chat</div>
          {models.length === 0 && <div className="menu-empty">Aucun modèle disponible</div>}
          {models.map((model) => (
            <button
              key={model}
              className={`menu-item${model === value ? " active" : ""}`}
              onClick={() => {
                onChange(model);
                setOpen(false);
              }}
            >
              <span>{model}</span>
              {model === value && (
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.6" strokeLinecap="round" strokeLinejoin="round">
                  <path d="m20 6-11 11-5-5" />
                </svg>
              )}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
