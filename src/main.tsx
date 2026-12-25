import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "@/app";
import { setCore } from "@/core/core";
import { AskKey } from "@/screens/ask-key";
import "@/index.css";

/** Chooses how to talk to the core. Returns false if the page needs a key first. */
async function findCore() {
  if ("__TAURI_INTERNALS__" in window) setCore((await import("@/core/tauri")).tauri());
  // In development, the page in a browser uses test data.
  else if (import.meta.env.DEV) setCore((await import("../dev/fixture")).fixture());
  else {
    const { findKey, web } = await import("@/core/web");
    const key = findKey();
    if (!key) return false;
    setCore(web(key));
  }
  return true;
}

const ready = await findCore();
createRoot(document.getElementById("root")!).render(<StrictMode>{ready ? <App /> : <AskKey />}</StrictMode>);
