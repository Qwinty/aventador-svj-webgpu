// Whether a frame would show anything new.
import type { FrameInput } from '../contracts';
import { liveKey } from './temporal';

/** Everything the accumulated image depends on. */
function viewKey({ camera, view, live }: FrameInput): string {
  return JSON.stringify([camera, view.body, view.paint, view.repaint, view.floor, view.aov, view.headlights, view.dust, view.hall, view.light, view.relight, view.lamps, view.lens, liveKey(live)]);
}

/** Whether a frame shows the same as the one before. */
export class Watch {
  private key = '';
  private pose = new Float32Array(0);
  changed(input: FrameInput): boolean {
    const key = viewKey(input);
    if (key === this.key && !input.pose.some((v, i) => v !== this.pose[i])) return false;
    this.key = key;
    this.pose = input.pose.slice();
    return true;
  }
}
