// Pont entre l'interface et l'application .NET (WebView2).

interface WebViewBridge {
  postMessage(message: string): void;
  addEventListener(type: "message", listener: (event: MessageEvent) => void): void;
}

declare global {
  interface Window {
    chrome?: { webview?: WebViewBridge };
  }
}

interface Pending {
  resolve: (value: unknown) => void;
  reject: (error: Error) => void;
}

const pending = new Map<number, Pending>();
const handlers = new Map<string, Set<(payload: unknown) => void>>();
let sequence = 0;
let started = false;

export const hasBridge = typeof window !== "undefined" && Boolean(window.chrome?.webview);

export function startBridge(): void {
  if (started || !window.chrome?.webview) return;
  started = true;

  window.chrome.webview.addEventListener("message", (event: MessageEvent) => {
    const data = event.data;
    if (!data || typeof data !== "object") return;

    if (typeof data.id === "number") {
      const call = pending.get(data.id);
      if (!call) return;
      pending.delete(data.id);
      if (data.error) call.reject(new Error(String(data.error)));
      else call.resolve(data.result);
      return;
    }

    if (typeof data.event === "string") {
      const set = handlers.get(data.event);
      if (set) set.forEach((handler) => handler(data.payload));
    }
  });
}

export function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    if (!window.chrome?.webview) {
      reject(new Error("Pont indisponible"));
      return;
    }
    const id = ++sequence;
    pending.set(id, { resolve: resolve as (value: unknown) => void, reject });
    window.chrome.webview.postMessage(JSON.stringify({ id, cmd, args: args ?? {} }));
  });
}

export function on(event: string, handler: (payload: any) => void): () => void {
  let set = handlers.get(event);
  if (!set) {
    set = new Set();
    handlers.set(event, set);
  }
  set.add(handler);
  return () => {
    set?.delete(handler);
  };
}
