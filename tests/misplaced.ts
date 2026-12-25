/** What isn't well placed on the page. It runs in the browser, so it can't use anything from outside. */
export function misplaced() {
  type Box = { left: number; right: number; top: number; bottom: number };

  const tell = (one: Element) => (one.textContent?.trim() || one.getAttribute("aria-label") || one.getAttribute("placeholder") || one.tagName).slice(0, 60);
  // Only what is in front: a dialog hides the rest, and a screen reader's texts have no size.
  const front = document.querySelector("dialog[open]") ?? document.body;
  const seen = [...front.querySelectorAll<HTMLElement>("*")].filter((one) => one.checkVisibility({ opacityProperty: true, visibilityProperty: true }) && !one.closest(".sr-only, [inert], svg"));
  const own = (one: Element) => [...one.childNodes].filter((child) => child.nodeType === Node.TEXT_NODE && child.textContent?.trim());
  const texts = seen.filter((one) => own(one).length && !one.closest("option"));
  const controls = seen.filter((one) => one.matches("button, select, input:not(.sr-only), video"));

  const outside = [...texts, ...controls].filter((one) => {
    const { left, right } = one.getBoundingClientRect();
    const card = one.closest(".rounded-xl")?.getBoundingClientRect() ?? { left: 0, right: window.innerWidth };
    return left < Math.max(card.left, 0) - 1 || right > Math.min(card.right, window.innerWidth) + 1;
  });

  // A long name ends in "…" on purpose. A button or a label without that never hides a part of its text.
  const cut = [...texts, ...controls].filter((one) => {
    const { overflowX, textOverflow, display } = getComputedStyle(one);
    if (one.matches("input, select, video") || display === "inline" || textOverflow === "ellipsis" || one.scrollWidth <= one.clientWidth + 1) return false;
    return overflowX !== "visible" || (one.matches("button, label") && !one.querySelector(".truncate"));
  });

  /** The part of a box that you see: a list with its own scroll hides the rest. */
  const visible = (one: Element, { left, right, top, bottom }: Box): Box => {
    const box = { left, right, top, bottom };
    for (let up: Element | null = one; up; up = up.parentElement) {
      if (getComputedStyle(up).overflow === "visible") continue;
      const edge = up.getBoundingClientRect();
      box.left = Math.max(box.left, edge.left);
      box.right = Math.min(box.right, edge.right);
      box.top = Math.max(box.top, edge.top);
      box.bottom = Math.min(box.bottom, edge.bottom);
    }
    return box;
  };

  // Two texts, or a text and a control, one on top of the other.
  const boxes = [
    ...texts.flatMap((one) =>
      own(one).flatMap((text) => {
        const range = document.createRange();
        range.selectNode(text);
        return [...range.getClientRects()].map((box) => ({ one, ...visible(one, box) }));
      }),
    ),
    ...controls.map((one) => ({ one, ...visible(one, one.getBoundingClientRect()) })),
  ];
  // A menu, a time on a picture and the bar at the foot are over something on purpose.
  const layer = (one: Element) => one.closest("[popover], .absolute, .fixed, nav, aside, header");
  const over = boxes.flatMap((a, i) =>
    boxes.slice(i + 1).flatMap((b) => {
      if (a.one.contains(b.one) || b.one.contains(a.one) || layer(a.one) !== layer(b.one)) return [];
      const across = Math.min(a.right, b.right) - Math.max(a.left, b.left);
      const down = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top);
      return across > 2 && down > 4 ? [`${tell(a.one)} / ${tell(b.one)}`] : [];
    }),
  );

  // A comma far from the last letter of its word.
  const loose = [...document.querySelectorAll(".word > i")].flatMap((mark) => {
    const end = [...mark.previousElementSibling!.getClientRects()].at(-1)!;
    const { left, top } = mark.getBoundingClientRect();
    return Math.abs(left - end.right) > 3 || top > end.bottom ? [mark.parentElement!.textContent] : [];
  });

  const squeezed = controls.filter((one) => {
    const { width, height } = one.getBoundingClientRect();
    return width < 16 || height < 16;
  });

  return { outside: outside.map(tell), cut: cut.map(tell), over, loose, squeezed: squeezed.map(tell) };
}
