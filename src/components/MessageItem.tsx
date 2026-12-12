import { useEffect, useRef, useState } from "react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import type { Message } from "../lib/types";
import { clock } from "../lib/format";

const mdComponents = {
  a: (props: React.AnchorHTMLAttributes<HTMLAnchorElement>) => (
    <a {...props} target="_blank" rel="noreferrer" />
  ),
  table: (props: React.TableHTMLAttributes<HTMLTableElement>) => (
    <div className="table-wrap">
      <table {...props} />
    </div>
  ),
};

interface Props {
  message: Message;
}

export default function MessageItem({ message }: Props) {
  const [copied, setCopied] = useState(false);
  const timer = useRef<number | null>(null);

  useEffect(() => () => {
    if (timer.current) window.clearTimeout(timer.current);
  }, []);

  async function copy() {
    try {
      await navigator.clipboard.writeText(message.content);
      setCopied(true);
      if (timer.current) window.clearTimeout(timer.current);
      timer.current = window.setTimeout(() => setCopied(false), 1400);
    } catch {
      /* clipboard refused */
    }
  }

  if (message.role === "user") {
    return (
      <div className="msg msg-user">
        <div className="msg-user-body">
          <p className="msg-user-text">{message.content}</p>
          <div className="msg-meta">
            <span>{clock(message.created_at)}</span>
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className={`msg msg-assistant${message.failed ? " msg-failed" : ""}`}>
      <div className="avatar" aria-hidden="true">
        <span className="sprout" />
      </div>
      <div className="msg-body">
        <div className="msg-head">
          <span className="msg-author">Allium</span>
          {message.model && <span className="msg-model">{message.model}</span>}
          <button className="ghost-btn copy-btn" onClick={copy} title="Copier le message">
            {copied ? "Copié" : "Copier"}
          </button>
        </div>
        <div className="markdown">
          <ReactMarkdown remarkPlugins={[remarkGfm]} components={mdComponents}>
            {message.content}
          </ReactMarkdown>
        </div>
      </div>
    </div>
  );
}
