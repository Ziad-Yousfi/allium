import type { Chat } from "./types";

export function timeAgo(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return "";
  const diff = Date.now() - date.getTime();
  const min = Math.round(diff / 60000);
  if (min < 1) return "à l'instant";
  if (min < 60) return `il y a ${min} min`;
  const hours = Math.round(min / 60);
  if (hours < 24) return `il y a ${hours} h`;
  const days = Math.round(hours / 24);
  if (days === 1) return "hier";
  if (days < 7) return `il y a ${days} j`;
  return date.toLocaleDateString("fr-FR", { day: "2-digit", month: "short" });
}

export function clock(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return "";
  return date.toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" });
}

export function shortModel(model: string): string {
  return model
    .replace(/[-_]/g, " ")
    .replace(/\s+/g, " ")
    .trim();
}

export interface ChatGroup {
  label: string;
  items: Chat[];
}

export function groupChats(chats: Chat[]): ChatGroup[] {
  const now = new Date();
  const startOfToday = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
  const week = startOfToday - 6 * 86400000;

  const today: Chat[] = [];
  const last7: Chat[] = [];
  const older: Chat[] = [];

  for (const chat of chats) {
    const ts = new Date(chat.updated_at).getTime();
    if (Number.isNaN(ts) || ts >= startOfToday) today.push(chat);
    else if (ts >= week) last7.push(chat);
    else older.push(chat);
  }

  return [
    { label: "Aujourd'hui", items: today },
    { label: "7 derniers jours", items: last7 },
    { label: "Plus ancien", items: older },
  ].filter((group) => group.items.length > 0);
}
