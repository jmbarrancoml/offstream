import type { Clip } from "@/core/types";

/** How many seconds the clips add up to, or null when there are none and the whole video stays. */
export function kept(clips: Clip[]): number | null {
  return clips.length ? clips.reduce((total, { from, to }) => total + to - from, 0) : null;
}
