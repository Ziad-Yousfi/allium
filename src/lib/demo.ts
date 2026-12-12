// Aperçu web de l'interface (développement uniquement, sans Tauri).
// Les données sont fausses : elles servent seulement à voir le design.

import type { Chat, Message, Settings } from "./types";

let settings: Settings = {
  base_url: "http://127.0.0.1:8080/v1",
  api_key: "cle-de-demonstration",
  model: "Qwen3.5-9B",
  theme: "emerald",
};

let nextId = 10;
let chats: Chat[] = [
  {
    id: 1,
    title: "hi",
    model: "Qwen3.5-9B",
    created_at: new Date(Date.now() - 3600_000).toISOString(),
    updated_at: new Date(Date.now() - 120_000).toISOString(),
  },
  {
    id: 2,
    title: "Nouveau chat",
    model: "Ternary Bonsai 2.5 27B",
    created_at: new Date(Date.now() - 90_000).toISOString(),
    updated_at: new Date(Date.now() - 60_000).toISOString(),
  },
];

let messages: Record<number, Message[]> = {
  1: [
    {
      id: 1,
      role: "user",
      content: "Bonjour ! Peux-tu m'expliquer ce que fait ce projet ?",
      model: null,
      created_at: new Date(Date.now() - 300_000).toISOString(),
    },
    {
      id: 2,
      role: "assistant",
      content:
        "Bien sûr. **Allium** est une application de bureau locale :\n\n- elle garde tout l'historique dans une base SQLite ;\n- elle sépare chaque discussion en un chat indépendant ;\n- elle parle à deux modèles sur ton réseau local.\n\n```rust\nfn main() {\n    println!(\"Allium prêt\");\n}\n```\n\nTu peux créer un nouveau chat avec le bouton en haut à gauche.",
      model: "Qwen3.5-9B",
      created_at: new Date(Date.now() - 290_000).toISOString(),
    },
  ],
  2: [],
};

const delay = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

export async function demoInvoke(cmd: string, args?: Record<string, any>): Promise<any> {
  switch (cmd) {
    case "get_settings":
      return settings;
    case "save_settings":
      settings = args?.settings;
      return null;
    case "list_models":
      await delay(50);
      return ["Qwen3.5-9B", "Ternary Bonsai 2.5 27B"];
    case "list_chats":
      await delay(20);
      return [...chats];
    case "create_chat": {
      const chat: Chat = {
        id: nextId++,
        title: "Nouveau chat",
        model: args?.model ?? settings.model,
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
      };
      chats = [chat, ...chats];
      messages[chat.id] = [];
      return chat;
    }
    case "get_messages":
      return messages[args?.chatId] ?? [];
    case "rename_chat": {
      chats = chats.map((c) => (c.id === args?.chatId ? { ...c, title: args.title } : c));
      return null;
    }
    case "delete_chat": {
      chats = chats.filter((c) => c.id !== args?.chatId);
      delete messages[args?.chatId];
      return null;
    }
    case "set_chat_model":
      chats = chats.map((c) => (c.id === args?.chatId ? { ...c, model: args.model } : c));
      return null;
    case "cancel":
      return null;
    case "send_message": {
      const chatId: number = args?.chatId;
      await delay(900);
      const reply: Message = {
        id: nextId++,
        role: "assistant",
        content: `Aperçu de démonstration. Le vrai serveur répondrait ici.\n\n> Message reçu : « ${args?.text} »`,
        model: args?.model ?? settings.model,
        created_at: new Date().toISOString(),
      };
      messages[chatId] = [...(messages[chatId] ?? []), reply];
      chats = chats.map((c) => (c.id === chatId ? { ...c, updated_at: new Date().toISOString() } : c));
      return reply;
    }
    case "version":
      return "1.0.0";
    case "check_update":
      await delay(400);
      return {
        current: "1.0.0",
        latest: "1.0.0",
        available: false,
        page: "https://github.com/Ziad-Yousfi/allium/releases",
        asset_url: "",
        asset_size: 0,
      };
    case "install_update":
      throw new Error("Aperçu web : la mise à jour marche seulement dans l'application.");
    default:
      throw new Error(`commande inconnue : ${cmd}`);
  }
}
