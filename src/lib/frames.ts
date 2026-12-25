import type { Strip } from "@/core/types";

/** The style that shows the frame of one second of the video, at the height you ask for. */
export function frameAt(strip: Strip, duration: number, seconds: number, height: number): React.CSSProperties {
  const wide = (height * strip.width) / strip.height;
  const perSheet = strip.columns * strip.rows;
  const total = Math.max(1, Math.ceil(duration / strip.every));
  const frame = Math.min(total - 1, Math.max(0, Math.floor(seconds / strip.every)));
  const sheet = Math.min(strip.sheets.length - 1, Math.floor(frame / perSheet));
  const place = frame - sheet * perSheet;
  // The last sheet is cut to the frames it has.
  const inSheet = Math.min(perSheet, total - sheet * perSheet);
  return {
    backgroundImage: `url("${strip.sheets[sheet]}")`,
    backgroundSize: `${Math.min(strip.columns, inSheet) * wide}px ${Math.ceil(inSheet / strip.columns) * height}px`,
    backgroundPosition: `-${(place % strip.columns) * wide}px -${Math.floor(place / strip.columns) * height}px`,
  };
}
