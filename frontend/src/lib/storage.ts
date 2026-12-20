/** What this browser remembers for this address. When it blocks the storage,
 * the open page remembers until it is closed. */
const page = new Map<string, string>();

export function recall(name: string): string | null {
  try {
    return localStorage.getItem(name);
  } catch {
    return page.get(name) ?? null;
  }
}

export function remember(name: string, value: string) {
  try {
    localStorage.setItem(name, value);
  } catch {
    page.set(name, value);
  }
}
