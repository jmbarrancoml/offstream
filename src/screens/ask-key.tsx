import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { t } from "@/text/text";

/** Asks for the key, when you open the page without it in the address. */
export function AskKey() {
  async function open(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const text = String(new FormData(event.currentTarget).get("key") ?? "").trim();
    if (text) (await import("@/core/web")).saveKey(text);
  }

  return (
    <main className="flex min-h-dvh items-center justify-center p-4">
      <form onSubmit={open} className="flex w-full max-w-sm flex-col gap-3 rounded-xl border bg-card p-5 shadow-sm">
        <label htmlFor="key" className="font-medium">
          {t.key.title}
        </label>
        <p className="text-muted-foreground">{t.key.text}</p>
        <Input id="key" name="key" type="password" autoComplete="current-password" autoFocus />
        <Button type="submit">{t.key.open}</Button>
      </form>
    </main>
  );
}
