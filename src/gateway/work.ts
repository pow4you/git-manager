// Gateway: how far along the work is that the user waits for.
import { listen } from "@tauri-apps/api/event";

/** What the backend says about work under way (`core/telling.rs`). */
export type WorkTold =
  | { type: "part"; part: string; percent: number | null }
  | { type: "steps"; steps: { name: string; size: number }[] }
  | { type: "step"; done: number; of: number };

export const workEvents = {
  progress: (handler: (told: WorkTold) => void) => listen<WorkTold>("work-progress", (e) => handler(e.payload)),
};
