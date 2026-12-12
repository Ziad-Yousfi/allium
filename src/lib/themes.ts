export interface Theme {
  id: string;
  label: string;
  color: string;
}

export const THEMES: Theme[] = [
  { id: "emerald", label: "Émeraude", color: "#6ee7a4" },
  { id: "ocean", label: "Océan", color: "#63a4ff" },
  { id: "violet", label: "Violet", color: "#b18cff" },
  { id: "amber", label: "Ambre", color: "#f5c264" },
  { id: "rose", label: "Rose", color: "#ff8fa8" },
  { id: "slate", label: "Ardoise", color: "#bec8d6" },
];

export const DEFAULT_THEME = "emerald";

export function themeIds(): string[] {
  return THEMES.map((theme) => theme.id);
}
