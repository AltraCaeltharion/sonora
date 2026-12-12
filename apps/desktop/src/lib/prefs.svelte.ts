// Appearance and behaviour preferences, persisted in the webview's local
// storage so they survive restarts without touching the audio engine config.

export type Accent = 'green' | 'blue' | 'violet' | 'amber' | 'rose';
export type StartTab = 'effects' | 'soundboard' | 'devices' | 'streams' | 'routing' | 'settings';

export const ACCENTS: { id: Accent; label: string; value: string; soft: string; line: string }[] = [
  { id: 'green', label: 'settings.accent.green', value: '#c3f53f', soft: 'rgba(195, 245, 63, 0.14)', line: 'rgba(195, 245, 63, 0.35)' },
  { id: 'blue', label: 'settings.accent.blue', value: '#7cc4ff', soft: 'rgba(124, 196, 255, 0.14)', line: 'rgba(124, 196, 255, 0.35)' },
  { id: 'violet', label: 'settings.accent.violet', value: '#c49bff', soft: 'rgba(196, 155, 255, 0.14)', line: 'rgba(196, 155, 255, 0.35)' },
  { id: 'amber', label: 'settings.accent.amber', value: '#ffc46b', soft: 'rgba(255, 196, 107, 0.14)', line: 'rgba(255, 196, 107, 0.35)' },
  { id: 'rose', label: 'settings.accent.rose', value: '#ff9bb5', soft: 'rgba(255, 155, 181, 0.14)', line: 'rgba(255, 155, 181, 0.35)' },
];

const STORAGE = 'sonora.prefs';

interface Saved {
  accent: Accent;
  reduceMotion: boolean;
  startTab: StartTab;
}

const DEFAULTS: Saved = { accent: 'green', reduceMotion: false, startTab: 'effects' };

function load(): Saved {
  if (typeof localStorage === 'undefined') return DEFAULTS;
  try {
    const parsed = JSON.parse(localStorage.getItem(STORAGE) ?? '{}') as Partial<Saved>;
    return {
      accent: ACCENTS.some((item) => item.id === parsed.accent) ? parsed.accent! : DEFAULTS.accent,
      reduceMotion: parsed.reduceMotion === true,
      startTab: parsed.startTab ?? DEFAULTS.startTab,
    };
  } catch {
    return DEFAULTS;
  }
}

const saved = load();

export const prefs = $state<Saved>(saved);

export function setAccent(accent: Accent) {
  prefs.accent = accent;
  apply();
  persist();
}

export function setReduceMotion(value: boolean) {
  prefs.reduceMotion = value;
  apply();
  persist();
}

export function setStartTab(tab: StartTab) {
  prefs.startTab = tab;
  persist();
}

export function resetPrefs() {
  prefs.accent = DEFAULTS.accent;
  prefs.reduceMotion = DEFAULTS.reduceMotion;
  prefs.startTab = DEFAULTS.startTab;
  apply();
  persist();
}

export function apply() {
  if (typeof document === 'undefined') return;
  const accent = ACCENTS.find((item) => item.id === prefs.accent) ?? ACCENTS[0];
  const root = document.documentElement;
  root.style.setProperty('--accent', accent.value);
  root.style.setProperty('--accent-soft', accent.soft);
  root.style.setProperty('--accent-line', accent.line);
  root.classList.toggle('reduce-motion', prefs.reduceMotion);
}

function persist() {
  if (typeof localStorage === 'undefined') return;
  localStorage.setItem(
    STORAGE,
    JSON.stringify({
      accent: prefs.accent,
      reduceMotion: prefs.reduceMotion,
      startTab: prefs.startTab,
    }),
  );
}
