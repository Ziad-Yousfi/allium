export interface Chat {
  id: number;
  title: string;
  model: string;
  created_at: string;
  updated_at: string;
}

export interface Message {
  id: number;
  role: "user" | "assistant" | "system";
  content: string;
  model: string | null;
  created_at: string;
  pending?: boolean;
  failed?: boolean;
}

export interface Settings {
  base_url: string;
  api_key: string;
  model: string;
  theme: string;
}

export interface UpdateInfo {
  current: string;
  latest: string;
  available: boolean;
  page: string;
  asset_url: string;
  asset_size: number;
}
