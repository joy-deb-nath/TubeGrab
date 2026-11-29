// Small platform helpers so shortcuts and labels match the OS.

export const isMac = /Mac|iPhone|iPad/.test(navigator.userAgent);

/** The primary shortcut modifier: ⌘ on macOS, Ctrl elsewhere. */
export function isMod(e: KeyboardEvent | MouseEvent): boolean {
  return isMac ? e.metaKey : e.ctrlKey;
}

/** "⌘1" on macOS, "Ctrl+1" elsewhere. */
export function shortcut(key: string): string {
  return isMac ? `⌘${key.toUpperCase()}` : `Ctrl+${key.toUpperCase()}`;
}

/** Key caps for the paste hint: ["⌘", "V"] or ["Ctrl", "V"]. */
export const modKeyLabel = isMac ? "⌘" : "Ctrl";
