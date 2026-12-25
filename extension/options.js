import { readAddress } from "./address.js";

const form = document.querySelector("form");
const field = document.querySelector("input");
const said = document.querySelector("output");

field.value = (await chrome.storage.local.get("address")).address ?? "";

form.addEventListener("submit", async (event) => {
  event.preventDefault();
  const address = field.value.trim();
  const app = readAddress(address);
  if (address && !app) {
    said.textContent = "Paste the whole address, including the key";
    return;
  }
  // The browser asks you before it lets the extension talk to that computer.
  if (app && !(await chrome.permissions.request({ origins: [`${new URL(app.origin).protocol}//${new URL(app.origin).hostname}/*`] }))) {
    said.textContent = "The extension needs that permission to send links there";
    return;
  }
  await chrome.storage.local.set({ address });
  said.textContent = "Saved";
});
