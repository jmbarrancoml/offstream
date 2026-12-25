import { appLink, readAddress } from "./address.js";

const MENU = "send";

chrome.runtime.onInstalled.addListener(() => {
  chrome.contextMenus.create({ id: MENU, title: "Download with Offstream", contexts: ["page", "link", "video", "audio"] });
});

chrome.contextMenus.onClicked.addListener((info, tab) => {
  // A player often has a "blob:" address, which only works inside its page.
  const url = [info.linkUrl, info.srcUrl, info.pageUrl].find((one) => /^https?:/.test(one ?? ""));
  if (url) void send(url, tab);
});

chrome.action.onClicked.addListener((tab) => {
  if (/^https?:/.test(tab.url ?? "")) void send(tab.url, tab);
  else void say(tab, "!", "This isn't a web page");
});

/** Sends a link to the address saved in the options, or to the app on this computer if there isn't one. */
async function send(url, tab) {
  const { address = "" } = await chrome.storage.local.get("address");
  const app = readAddress(address);
  if (!app) {
    await chrome.tabs.update(tab.id, { url: appLink(url) });
    return;
  }
  try {
    const answer = await fetch(`${app.origin}/add`, { method: "POST", headers: { Authorization: `Bearer ${app.key}` }, body: JSON.stringify({ url }) });
    const said = await answer.json();
    if (answer.ok) await say(tab, "✓", `Downloading ${said.title}`);
    else await say(tab, "!", answer.status === 401 ? "The key has changed. Paste the new address in the extension's options." : (said.detail ?? "The app didn't accept the link"));
  } catch {
    await say(tab, "!", "The app isn't open, or this computer can't reach it");
  }
}

/** Shows a mark on the button for four seconds, with the message in its tooltip. */
async function say(tab, text, title) {
  const { id: tabId } = tab;
  await Promise.all([
    chrome.action.setBadgeBackgroundColor({ tabId, color: "#1d1d1f" }),
    chrome.action.setBadgeTextColor?.({ tabId, color: "#ffffff" }),
    chrome.action.setBadgeText({ tabId, text }),
    chrome.action.setTitle({ tabId, title }),
  ]);
  // The tab may be gone by then.
  setTimeout(() => chrome.action.setBadgeText({ tabId, text: "" }).catch(() => {}), 4000);
}
