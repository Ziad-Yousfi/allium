import { useMemo, useState } from "react";
import type { Chat } from "../lib/types";
import { groupChats, timeAgo } from "../lib/format";

interface Props {
  chats: Chat[];
  activeId: number | null;
  busyChatId: number | null;
  onSelect: (id: number) => void;
  onNew: () => void;
  onDelete: (id: number) => void;
  onOpenSettings: () => void;
  online: boolean;
  collapsed: boolean;
  onToggle: () => void;
}

export default function Sidebar({ chats, activeId, busyChatId, onSelect, onNew, onDelete, onOpenSettings, online, collapsed, onToggle }: Props) {
  const [query, setQuery] = useState("");
  const [confirmId, setConfirmId] = useState<number | null>(null);

  const filtered = useMemo(() => {
    const term = query.trim().toLowerCase();
    if (!term) return chats;
    return chats.filter((chat) => chat.title.toLowerCase().includes(term));
  }, [chats, query]);

  const groups = useMemo(() => groupChats(filtered), [filtered]);

  return (
    <aside className={`sidebar${collapsed ? " collapsed" : ""}`}>
      <div className="brand">
        <div className="brand-mark" aria-hidden="true">
          <span className="sprout big" />
        </div>
        <div className="brand-text">
          <strong>Allium</strong>
          <span>chat local</span>
        </div>
        <span className={`dot ${online ? "online" : "offline"}`} title={online ? "Serveur joignable" : "Serveur hors ligne"} />
        <button
          className="collapse"
          onClick={onToggle}
          aria-expanded={!collapsed}
          title={collapsed ? "Afficher l'historique" : "Réduire l'historique"}
        >
          <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.1" strokeLinecap="round" strokeLinejoin="round">
            {collapsed ? <path d="m9 6 6 6-6 6" /> : <path d="m15 6-6 6 6 6" />}
          </svg>
        </button>
      </div>

      <button className="new-chat" onClick={onNew} title="Nouveau chat">
        <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round">
          <path d="M12 5v14M5 12h14" />
        </svg>
        <span>Nouveau chat</span>
      </button>

      <div className="search">
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round">
          <circle cx="11" cy="11" r="7" />
          <path d="m20 20-3.5-3.5" />
        </svg>
        <input
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          placeholder="Rechercher…"
          spellCheck={false}
        />
        {query && (
          <button className="clear" onClick={() => setQuery("")} title="Effacer">
            ×
          </button>
        )}
      </div>

      <div className="chat-list">
        {groups.length === 0 && (
          <p className="list-empty">{query ? "Aucun résultat" : "Aucune conversation"}</p>
        )}
        {groups.map((group) => (
          <div key={group.label} className="group">
            <div className="group-label">{group.label}</div>
            {group.items.map((chat) => {
              const active = chat.id === activeId;
              const confirming = confirmId === chat.id;
              return (
                <div
                  key={chat.id}
                  className={`chat-item${active ? " active" : ""}`}
                  onClick={() => onSelect(chat.id)}
                  role="button"
                  tabIndex={0}
                  onKeyDown={(event) => {
                    if (event.key === "Enter") onSelect(chat.id);
                  }}
                >
                  <div className="chat-item-main">
                    <span className="chat-title">{chat.title || "Nouveau chat"}</span>
                    <span className="chat-sub">
                      {chat.model}
                      <em>·</em>
                      {timeAgo(chat.updated_at)}
                    </span>
                  </div>
                  {chat.id === busyChatId && <span className="pulse" title="En cours" />}
                  {confirming ? (
                    <div className="confirm" onClick={(event) => event.stopPropagation()}>
                      <button
                        className="confirm-yes"
                        onClick={() => {
                          onDelete(chat.id);
                          setConfirmId(null);
                        }}
                      >
                        Supprimer
                      </button>
                      <button className="confirm-no" onClick={() => setConfirmId(null)}>
                        Non
                      </button>
                    </div>
                  ) : (
                    <button
                      className="chat-delete"
                      title="Supprimer la conversation"
                      onClick={(event) => {
                        event.stopPropagation();
                        setConfirmId(chat.id);
                      }}
                    >
                      <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round">
                        <path d="M4 7h16M9 7V5h6v2M6 7l1 13h10l1-13" />
                      </svg>
                    </button>
                  )}
                </div>
              );
            })}
          </div>
        ))}
      </div>

      <button className="sidebar-foot" onClick={onOpenSettings} title="Paramètres">
        <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round">
          <circle cx="12" cy="12" r="3.2" />
          <path d="M19.4 15a1.7 1.7 0 0 0 .3 1.9l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-2.9 1.2 2 2 0 1 1-4 0 1.7 1.7 0 0 0-2.9-1.2l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1A1.7 1.7 0 0 0 3 15a2 2 0 1 1 0-4 1.7 1.7 0 0 0 1.5-2.9l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1A1.7 1.7 0 0 0 10 4a2 2 0 1 1 4 0 1.7 1.7 0 0 0 2.9 1.5l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1A1.7 1.7 0 0 0 21 11a2 2 0 1 1 0 4 1.7 1.7 0 0 0-1.6 0Z" />
        </svg>
        <span>Paramètres</span>
      </button>
    </aside>
  );
}
