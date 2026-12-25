import { core } from "@/core/core";
import { t } from "@/text/text";

/** The label for `core.reveal`, which shows the file in its folder, or saves it if you're on a phone. */
export const revealLabel = () => (core.local ? t.jobs.show : t.jobs.save);

/** Copies a text. Browsers only have the clipboard on https pages, and a phone opens this one over http. */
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
