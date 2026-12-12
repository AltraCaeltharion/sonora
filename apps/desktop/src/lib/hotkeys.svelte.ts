/**
 * Pad shortcuts.
 *
 * Two listeners share this module: while a pad is capturing, the App playback
 * handler stays out of the way; once captured, the combo string is persisted by
 * the engine. Keys are matched on `KeyboardEvent.code`, so the shortcut keeps
 * working when the keyboard layout changes.
 */

export const hotkeyCapture = $state<{ padId: number | null }>({ padId: null });

/** Set whenever a pad fires, so the grid can flash it even when the key came
 *  from the global handler in App.svelte. */
export const padTrigger = $state<{ id: number | null; at: number }>({ id: null, at: 0 });

export function markTriggered(id: number) {
  const at = Date.now();
  padTrigger.id = id;
  padTrigger.at = at;
  setTimeout(() => {
    if (padTrigger.at === at) padTrigger.id = null;
  }, 420);
}

const MODIFIERS = new Set(['Control', 'Shift', 'Alt', 'Meta']);

const NAMED: Record<string, string> = {
  Space: 'Space',
  Enter: 'Enter',
  NumpadEnter: 'NumEnter',
  Tab: 'Tab',
  Backspace: 'Backspace',
  Delete: 'Delete',
  Insert: 'Insert',
  Home: 'Home',
  End: 'End',
  PageUp: 'PageUp',
  PageDown: 'PageDown',
  Escape: 'Esc',
  ArrowUp: 'Up',
  ArrowDown: 'Down',
  ArrowLeft: 'Left',
  ArrowRight: 'Right',
  Minus: '-',
  Equal: '=',
  BracketLeft: '[',
  BracketRight: ']',
  Semicolon: ';',
  Quote: "'",
  Comma: ',',
  Period: '.',
  Slash: '/',
  Backslash: '\\',
  Backquote: '`',
};

const NUMPAD: Record<string, string> = {
  NumpadAdd: 'Num+',
  NumpadSubtract: 'Num-',
  NumpadMultiply: 'Num*',
  NumpadDivide: 'Num/',
  NumpadDecimal: 'Num.',
};

/** Canonical combo string for a keydown event, or `null` for a bare modifier. */
export function comboFromEvent(event: KeyboardEvent): string | null {
  if (MODIFIERS.has(event.key)) return null;
  const key = keyName(event.code);
  if (!key) return null;

  const parts: string[] = [];
  if (event.ctrlKey) parts.push('Ctrl');
  if (event.altKey) parts.push('Alt');
  if (event.shiftKey) parts.push('Shift');
  if (event.metaKey) parts.push('Meta');
  parts.push(key);
  return parts.join('+');
}

function keyName(code: string): string | null {
  if (/^Key[A-Z]$/.test(code)) return code.slice(3);
  if (/^Digit\d$/.test(code)) return code.slice(5);
  if (/^Numpad\d$/.test(code)) return `Num${code.slice(6)}`;
  if (/^F\d{1,2}$/.test(code)) return code;
  return NAMED[code] ?? NUMPAD[code] ?? null;
}

/** Compare a stored combo with a live event, ignoring case. */
export function matches(event: KeyboardEvent, stored: string): boolean {
  const combo = comboFromEvent(event);
  if (!combo) return false;
  return combo.toLowerCase() === stored.trim().toLowerCase();
}

/** Pretty label for a stored combo. */
export function comboLabel(stored: string): string {
  return stored || '—';
}
