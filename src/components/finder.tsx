import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { core } from "@/core/core";
import type { Found } from "@/core/types";
import { address } from "@/lib/format";
import { takeFound } from "@/state";
import { t } from "@/text/text";

/** Opens a page that yt-dlp can't read in another window, and lists the videos that the page loads. */
export function Finder({ id, url }: { id: string; url: string }) {
  const [open, setOpen] = useState(false);
  const [found, setFound] = useState<Found[]>([]);

  useEffect(() => {
    if (!open) return;
    const stop = core.onFound((one) => setFound((had) => (had.some(({ url }) => url === one.url) ? had : [...had, one])));
    void core.openFinder(url);
    return () => {
      stop();
      void core.closeFinder();
    };
  }, [open, url]);

  if (!open)
    return (
      <Button variant="outline" size="sm" className="self-start" onClick={() => setOpen(true)}>
        {t.finder.open}
      </Button>
    );
  return (
    <div className="flex flex-col gap-2">
      <p role="status" className="text-muted-foreground">
        {found.length ? t.finder.found(found.length) : t.finder.hint}
      </p>
      {found.length > 0 && (
        <ul className="flex flex-col gap-1.5">
          {found.map((one) => (
            <li key={one.url} className="flex items-center gap-3">
              <span className="min-w-0 flex-1 truncate" title={one.url} data-selectable>
                {address(one.url).split("?")[0]}
              </span>
              <Button variant="outline" size="sm" onClick={() => void takeFound(id, one)}>
                {t.finder.use}
              </Button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
