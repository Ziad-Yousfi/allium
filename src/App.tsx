import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api } from "./lib/api";
import { on } from "./lib/bridge";
import type { Chat, Message, Settings } from "./lib/types";
import Sidebar from "./components/Sidebar";
import MessageList from "./components/MessageList";
import Composer from "./components/Composer";
import ModelMenu from "./components/ModelMenu";
import SettingsDialog from "./components/SettingsDialog";
import { DEFAULT_THEME } from "./lib/themes";

interface DeltaPayload {
  chat_id: number;
  text: string;
}

interface DonePayload {
  chat_id: number;
  message: Message;
}

interface ErrorPayload {
  chat_id: number;
  message: string;
}

export default function App() {
  const [chats, setChats] = useState<Chat[]>([]);
  const [activeId, setActiveId] = useState<number | null>(null);
  const [messages, setMessages] = useState<Message[]>([]);
  const [settings, setSettings] = useState<Settings>({
    base_url: "",
    api_key: "",
    model: "",
    theme: DEFAULT_THEME,
  });
  const [themePreview, setThemePreview] = useState<string | null>(null);
  const [models, setModels] = useState<string[]>([]);
  const [online, setOnline] = useState(false);
  const [busy, setBusy] = useState<number | null>(null);
  const [stream, setStream] = useState<{ chatId: number; text: string; model: string } | null>(null);
  const [draft, setDraft] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [showSettings, setShowSettings] = useState(false);
  const [title, setTitle] = useState("");
  const [booting, setBooting] = useState(true);
  const [sidebarCollapsed, setSidebarCollapsed] = useState(
    () => localStorage.getItem("allium.sidebar") === "closed"
  );

  const activeRef = useRef<number | null>(null);
  activeRef.current = activeId;

  const activeChat = useMemo(
    () => chats.find((chat) => chat.id === activeId) ?? null,
    [chats, activeId]
  );

  // Applique le thème choisi.
  useEffect(() => {
    document.documentElement.dataset.theme = themePreview ?? settings.theme ?? DEFAULT_THEME;
  }, [settings.theme, themePreview]);

  const refreshChats = useCallback(async () => {
    const list = await api.listChats();
    setChats(list);
    return list;
  }, []);

  const openChat = useCallback(async (id: number) => {
    setActiveId(id);
    setStream(null);
    setError(null);
    const rows = await api.getMessages(id);
    setMessages(rows);
  }, []);

  const createChat = useCallback(
    async (model: string) => {
      const chat = await api.createChat(model);
      await refreshChats();
      await openChat(chat.id);
      return chat;
    },
    [openChat, refreshChats]
  );

  // Démarrage : réglages, modèles, historique.
  useEffect(() => {
    let alive = true;
    (async () => {
      try {
        const saved = await api.getSettings();
        if (!alive) return;
        setSettings(saved);

        let available: string[] = [];
        try {
          available = await api.listModels();
        } catch {
          available = [];
        }
        if (!alive) return;
        setModels(available.length ? available : [saved.model]);
        setOnline(available.length > 0);

        const list = await api.listChats();
        if (!alive) return;
        setChats(list);
        if (list.length > 0) await openChat(list[0].id);
        else await createChat(saved.model);
      } catch (err) {
        setError(String(err));
      } finally {
        if (alive) setBooting(false);
      }
    })();
    return () => {
      alive = false;
    };
  }, [openChat, createChat]);

  useEffect(() => {
    if (activeChat) setTitle(activeChat.title);
  }, [activeChat]);

  // Écoute du flux envoyé par l'application.
  useEffect(() => {
    const offs = [
      on("allium://delta", (payload: DeltaPayload) => {
        if (payload.chat_id !== activeRef.current) return;
        setStream((prev) => ({ chatId: payload.chat_id, text: payload.text, model: prev?.model ?? "" }));
      }),
      on("allium://done", (payload: DonePayload) => {
        if (payload.chat_id === activeRef.current) {
          const done = payload.message;
          setMessages((prev) => (prev.some((m) => m.id === done.id) ? prev : [...prev, done]));
        }
        void refreshChats();
      }),
      on("allium://error", (payload: ErrorPayload) => {
        if (payload.chat_id !== activeRef.current) return;
        setError(payload.message);
      }),
    ];
    return () => offs.forEach((off) => off());
  }, [refreshChats]);

  async function handleSend(forced?: string) {
    const text = (forced ?? draft).trim();
    if (!text || activeId === null || busy !== null) return;
    const chatId = activeId;
    const model = activeChat?.model || settings.model;
    const temp: Message = {
      id: -Date.now(),
      role: "user",
      content: text,
      model: null,
      created_at: new Date().toISOString(),
    };

    setDraft("");
    setError(null);
    setMessages((prev) => [...prev, temp]);
    setBusy(chatId);
    setStream({ chatId, text: "", model });

    try {
      await api.sendMessage(chatId, text, model);
    } catch (err) {
      if (activeRef.current === chatId) {
        setMessages((prev) => prev.filter((m) => m.id !== temp.id));
        setDraft(text);
      }
      setError(String(err));
    } finally {
      setBusy(null);
      setStream(null);
      void refreshChats();
    }
  }

  async function handleStop() {
    if (activeId === null) return;
    try {
      await api.cancel(activeId);
    } catch {
      /* rien à faire */
    }
  }

  async function handleNewChat() {
    setError(null);
    await createChat(activeChat?.model || settings.model);
  }

  async function handleDelete(id: number) {
    await api.deleteChat(id);
    const list = await refreshChats();
    if (id === activeId) {
      if (list.length > 0) await openChat(list[0].id);
      else await createChat(settings.model);
    }
  }

  async function handleModel(model: string) {
    if (!activeChat || model === activeChat.model) return;
    await api.setChatModel(activeChat.id, model);
    setChats((prev) => prev.map((chat) => (chat.id === activeChat.id ? { ...chat, model } : chat)));
  }

  async function commitTitle() {
    if (!activeChat) return;
    const clean = title.trim() || "Nouveau chat";
    if (clean === activeChat.title) return;
    await api.renameChat(activeChat.id, clean);
    setChats((prev) => prev.map((chat) => (chat.id === activeChat.id ? { ...chat, title: clean } : chat)));
  }

  async function saveSettings(next: Settings) {
    await api.saveSettings(next);
    setSettings(next);
    setThemePreview(null);
    setShowSettings(false);
    try {
      const available = await api.listModels();
      if (available.length) {
        setModels(available);
        setOnline(true);
      } else {
        setModels([next.model]);
        setOnline(false);
      }
    } catch {
      setModels([next.model]);
      setOnline(false);
    }
  }

  const isBusy = busy !== null && busy === activeId;
  const status = isBusy
    ? "Génération en cours…"
    : online
      ? "Serveur prêt"
      : "Serveur hors ligne";

  return (
    <div className={`app${sidebarCollapsed ? " collapsed" : ""}`}>
      <Sidebar
        chats={chats}
        activeId={activeId}
        busyChatId={busy}
        onSelect={openChat}
        onNew={handleNewChat}
        onDelete={handleDelete}
        onOpenSettings={() => setShowSettings(true)}
        online={online}
        collapsed={sidebarCollapsed}
        onToggle={() =>
          setSidebarCollapsed((value) => {
            localStorage.setItem("allium.sidebar", value ? "open" : "closed");
            return !value;
          })
        }
      />

      <main className="main">
        <header className="topbar">
          <div className="title-wrap">
            <input
              className="chat-title-input"
              value={title}
              onChange={(event) => setTitle(event.target.value)}
              onBlur={commitTitle}
              onKeyDown={(event) => {
                if (event.key === "Enter") event.currentTarget.blur();
                if (event.key === "Escape" && activeChat) {
                  setTitle(activeChat.title);
                  event.currentTarget.blur();
                }
              }}
              placeholder="Nouveau chat"
              spellCheck={false}
            />
            <span className="subtitle">
              {activeChat ? `${messages.length} message${messages.length > 1 ? "s" : ""}` : "—"}
            </span>
          </div>
          <ModelMenu
            models={models}
            value={activeChat?.model || settings.model}
            onChange={handleModel}
          />
        </header>

        <MessageList
          messages={messages}
          streaming={stream && stream.chatId === activeId ? { text: stream.text, model: stream.model || activeChat?.model || "" } : null}
          thinking={isBusy}
          chatTitle={title}
          onSuggestion={(text) => handleSend(text)}
        />

        {error && (
          <div className="banner" role="alert">
            <span>{error}</span>
            <button className="ghost-btn" onClick={() => setError(null)}>
              Fermer
            </button>
          </div>
        )}

        <Composer
          value={draft}
          onChange={setDraft}
          onSend={() => handleSend()}
          onStop={handleStop}
          busy={isBusy}
          disabled={booting || activeId === null}
          status={status}
        />
      </main>

      {showSettings && (
        <SettingsDialog
          settings={settings}
          models={models}
          onTheme={setThemePreview}
          onClose={() => {
            setShowSettings(false);
            setThemePreview(null);
          }}
          onSave={saveSettings}
        />
      )}
    </div>
  );
}
