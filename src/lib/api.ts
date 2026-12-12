import { hasBridge, invoke, startBridge } from "./bridge";
import type { Chat, Message, Settings, UpdateInfo } from "./types";

startBridge();

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (hasBridge) return invoke<T>(cmd, args);
  if (import.meta.env.DEV) {
    const { demoInvoke } = await import("./demo");
    return demoInvoke(cmd, args) as Promise<T>;
  }
  throw new Error("Cette action demande l'application de bureau.");
}

export const api = {
  getSettings: () => call<Settings>("get_settings"),
  saveSettings: (settings: Settings) => call<void>("save_settings", { settings }),
  listModels: () => call<string[]>("list_models"),
  listChats: () => call<Chat[]>("list_chats"),
  createChat: (model: string) => call<Chat>("create_chat", { model }),
  renameChat: (chatId: number, title: string) => call<void>("rename_chat", { chatId, title }),
  deleteChat: (chatId: number) => call<void>("delete_chat", { chatId }),
  setChatModel: (chatId: number, model: string) => call<void>("set_chat_model", { chatId, model }),
  getMessages: (chatId: number) => call<Message[]>("get_messages", { chatId }),
  sendMessage: (chatId: number, text: string, model: string) =>
    call<Message>("send_message", { chatId, text, model }),
  cancel: (chatId: number) => call<void>("cancel", { chatId }),
  version: () => call<string>("version"),
  checkUpdate: () => call<UpdateInfo>("check_update"),
  installUpdate: (url: string) => call<string>("install_update", { url }),
};

export const isDesktop = hasBridge;
