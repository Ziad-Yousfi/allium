import { useEffect, useMemo, useRef } from "react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import type { Message } from "../lib/types";
import MessageItem from "./MessageItem";

interface Props {
  messages: Message[];
  streaming: { text: string; model: string } | null;
  thinking: boolean;
  chatTitle: string;
  onSuggestion: (text: string) => void;
}

const SUGGESTIONS = [
  "Explique-moi ce que fait ce projet.",
  "Écris une fonction de tri en Rust.",
  "Résume l'historique de notre discussion.",
];

export default function MessageList({ messages, streaming, thinking, chatTitle, onSuggestion }: Props) {
  const scrollRef = useRef<HTMLDivElement>(null);
  const stick = useRef(true);
  const lastCount = useRef(0);

  const streamMessage = useMemo<Message | null>(() => {
    if (!streaming || !streaming.text) return null;
    return {
      id: -1,
      role: "assistant",
      content: streaming.text,
      model: streaming.model,
      created_at: new Date().toISOString(),
    };
  }, [streaming]);

  useEffect(() => {
    const el = scrollRef.current;
    if (!el) return;
    const onScroll = () => {
      const distance = el.scrollHeight - el.scrollTop - el.clientHeight;
      stick.current = distance < 120;
    };
    el.addEventListener("scroll", onScroll, { passive: true });
    return () => el.removeEventListener("scroll", onScroll);
  }, []);

  useEffect(() => {
    const el = scrollRef.current;
    if (!el) return;
    const grew = messages.length !== lastCount.current;
    lastCount.current = messages.length;
    if (stick.current || grew) {
      el.scrollTo({ top: el.scrollHeight, behavior: grew ? "smooth" : "auto" });
    }
  }, [messages, streaming]);

  const empty = messages.length === 0 && !streamMessage && !thinking;

  return (
    <div className="messages" ref={scrollRef}>
      <div className="messages-inner">
        {empty ? (
          <div className="empty">
            <div className="empty-mark" aria-hidden="true">
              <span className="sprout big" />
            </div>
            <h2>{chatTitle === "Nouveau chat" ? "Comment je peux aider ?" : chatTitle}</h2>
            <p>Pose ta question, le modèle local y répond.</p>
            <div className="suggestions">
              {SUGGESTIONS.map((text) => (
                <button key={text} className="suggestion" onClick={() => onSuggestion(text)}>
                  {text}
                </button>
              ))}
            </div>
          </div>
        ) : (
          <>
            {messages.map((message) => (
              <MessageItem key={message.id} message={message} />
            ))}
            {thinking && !streamMessage && (
              <div className="msg msg-assistant">
                <div className="avatar" aria-hidden="true">
                  <span className="sprout" />
                </div>
                <div className="msg-body">
                  <div className="typing" aria-label="Le modèle réfléchit">
                    <span />
                    <span />
                    <span />
                  </div>
                </div>
              </div>
            )}
            {streamMessage && (
              <div className="msg msg-assistant">
                <div className="avatar" aria-hidden="true">
                  <span className="sprout" />
                </div>
                <div className="msg-body">
                  <div className="msg-head">
                    <span className="msg-author">Allium</span>
                    {streamMessage.model && <span className="msg-model">{streamMessage.model}</span>}
                  </div>
                  <div className="markdown streaming">
                    <ReactMarkdown remarkPlugins={[remarkGfm]}>{streamMessage.content}</ReactMarkdown>
                    <span className="caret" />
                  </div>
                </div>
              </div>
            )}
          </>
        )}
      </div>
    </div>
  );
}
