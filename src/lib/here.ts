import { core } from "@/core/core";
import { t } from "@/text/text";

/** What `core.reveal` does: it shows the file in its folder, or saves it on the phone that asks. */
export const revealLabel = () => (core.local ? t.jobs.show : t.jobs.save);

/** Copies a text. Browsers only give the clipboard to https pages, and a phone opens this one with http. */
export async function copyText(text: string) {
  if (navigator.clipboard) return navigator.clipboard.writeText(text);
  const field = document.createElement("textarea");
  field.value = text;
  field.style.position = "fixed";
  field.style.opacity = "0";
  document.body.append(field);
  field.select();
  document.execCommand("copy");
  field.remove();
}
