// Shapes the words of the "Chrome" lyrics away from the page's own thread.
import { shapeOf } from "./chromeShape";

export type Ask = { id: number; rgba: ArrayBuffer; w: number; h: number; em: number; round: number };
export type Answer = { id: number; data: Float32Array<ArrayBuffer>; tips: { x: number; y: number }[] };

onmessage = (e: MessageEvent<Ask>) => {
  const { id, rgba, w, h, em, round } = e.data,
    px = new Uint8Array(rgba),
    alpha = new Float32Array(w * h);
  for (let i = 0; i < alpha.length; i++) alpha[i] = px[i * 4 + 3] / 255;
  const { data, tips } = shapeOf(alpha, w, h, em, round);
  (postMessage as (m: Answer, move: Transferable[]) => void)({ id, data, tips }, [data.buffer]);
};
