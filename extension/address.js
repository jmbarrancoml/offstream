/**
 * Splits the address that the app gives in Settings, Phone and browser: "http://192.168.1.20:8765/#key=abc".
 * Null when it isn't one of those.
 */
export function readAddress(text) {
  if (!URL.canParse(text)) return null;
  const { protocol, origin, hash } = new URL(text);
  const key = new URLSearchParams(hash.slice(1)).get("key");
  return /^https?:$/.test(protocol) && key ? { origin, key } : null;
}

/** The link that opens the app on this computer with an address to download. */
export const appLink = (url) => `offstream://add?url=${encodeURIComponent(url)}`;
