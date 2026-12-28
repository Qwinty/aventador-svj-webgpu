// Mouse and touch on the canvas: hover, click, head turning in the seat, pinch.
import type { CameraState, Vec3 } from '../contracts';
import { targetInBoxes } from './boxes';
import { isKeyOfCar, type Controls } from './controls';
import { inHole, onReverseKey, targetOf, type TargetName } from './targets';

/** A press that travels further, lasts longer or gains a second finger is not a click. */
const CLICK_PX = { mouse: 5, pen: 8, touch: 12 };
const CLICK_MS = 600;
/** After a press on a button the cursor has gone on to something else once it is this far away. */
const MOVED_ON_PX = 24;
/** A click is answered within this time even when the graphics card is busy and its ray is late. */
const ANSWER_MS = 450;
/** The second click of a double-click, which belongs to the camera, does not close again what the first has opened. */
const DOUBLE_MS = 400;

export function bindPointer(controls: Controls): void {
  const { app, director, attention } = controls;
  const { canvas } = app;
  const touches = new Map<number, { x: number; y: number }>();
  /** `calm`: `Controls.calm` when it began. */
  let press: { id: number; x: number; y: number; t: number; slack: number; calm: boolean } | null = null;
  let pinch: { camera: CameraState; spread: number; x: number; y: number } | null = null;
  /** The right button, or the left one with Shift, has begun to move the picture. */
  let panning = false;
  let cursor: { x: number; y: number } | null = null;
  let pressed = { x: 0, y: 0 };
  /** The last click that moved a part. */
  let answered: { target: TargetName | null; t: number; x: number; y: number } = { target: null, t: -Infinity, x: 0, y: 0 };
  let picking = false;
  let repick = false;
  /** What the hover ray found, valid while the cursor rests and nothing moves. */
  let found: { x: number; y: number; t: number; target: TargetName | null } | null = null;

  const targetAt = async (x: number, y: number): Promise<TargetName | null> => {
    const hit = await app.pick(x / canvas.clientWidth, y / canvas.clientHeight);
    if (!hit) return null;
    const [x0, y0, z0] = hit.position;
    const at: Vec3 = [x0, y0 - controls.lift.raised, z0];
    if (onReverseKey(hit.part, at)) return 'reverse';
    // An open front lid is there to be clicked itself; what lies under it does not close it.
    return targetOf(hit.part) ?? (['deck', 'hood'] as const).find((lid) => inHole(lid, at) && !(lid === 'hood' && controls.openings.isOpen(lid))) ?? null;
  };

  /** What a click hit: known from hovering, else from a ray, else from the boxes when the ray is late or lost. */
  const clicked = async (x: number, y: number): Promise<TargetName | null> => {
    // A still picture is being path traced and a new ray waits behind that; the hover ray already knows.
    if (found && found.x === x && found.y === y && !controls.openingsMoving && app.camera.lastMoved < found.t && found.target === attention.over) return found.target;
    const seen = controls.picture;
    const boxes = () => {
      // A click may come before the first frame.
      const picture = seen ?? controls.picture;
      return picture && targetInBoxes(picture, app.ranges, x / canvas.clientWidth, y / canvas.clientHeight, canvas.clientWidth / canvas.clientHeight);
    };
    controls.setAsking({ x, y });
    let timer = 0;
    try {
      return await Promise.race([
        targetAt(x, y).catch(boxes),
        new Promise<TargetName | null>((resolve) => { timer = setTimeout(() => { if (seen ?? controls.picture) resolve(boxes()); }, ANSWER_MS); }),
      ]);
    } finally {
      clearTimeout(timer);
      controls.setAsking(null);
    }
  };

  /** One ray in flight; the latest position wins. */
  const refreshHover = async () => {
    found = null;
    if (picking) {
      repick = true;
      return;
    }
    picking = true;
    try {
      do {
        repick = false;
        const at = cursor;
        const t = performance.now();
        const target = at && controls.visible ? await targetAt(at.x, at.y) : null;
        if (at && at === cursor && !repick) found = { ...at, t, target };
        // The cursor may have left, or a drag begun, while the ray was out.
        attention.over = cursor && !press && controls.visible ? target : null;
        canvas.style.cursor = controls.answers(attention.over) ? 'pointer' : '';
      } while (repick);
    } finally {
      picking = false;
    }
  };

  const spread = () => {
    const [a, b] = touches.values();
    return Math.max(20, Math.hypot(a.x - b.x, a.y - b.y));
  };

  const middle = () => {
    const [a, b] = touches.values();
    return { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
  };

  canvas.addEventListener('pointerdown', (e) => {
    if (e.pointerType === 'touch') {
      touches.set(e.pointerId, { x: e.clientX, y: e.clientY });
      if (touches.size === 2) {
        press = null;
        pinch = { camera: app.camera.update(0), spread: spread(), ...middle() };
        controls.turning = true;
        return;
      }
    }
    press = e.button === 0 && touches.size < 2 ? { id: e.pointerId, x: e.clientX, y: e.clientY, t: e.timeStamp, slack: CLICK_PX[e.pointerType as keyof typeof CLICK_PX] ?? 5, calm: controls.calm } : null;
  });

  addEventListener('pointerdown', (e) => { pressed = { x: e.clientX, y: e.clientY }; }, true);

  // Capture phase on the window: runs before OrbitCamera's own listener, which a pinch or the seat must not reach.
  addEventListener('pointermove', (e) => {
    if (e.target !== canvas) {
      if (cursor) {
        cursor = null;
        attention.over = null;
        canvas.style.cursor = '';
      }
      return;
    }
    if (touches.has(e.pointerId)) touches.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (pinch) {
      if (touches.size === 2) {
        const { x, y } = middle();
        director.pinch(pinch.camera, spread() / pinch.spread, x - pinch.x, y - pinch.y);
      }
      e.stopImmediatePropagation();
      return;
    }
    if ((e.buttons & 2 || (e.buttons & 1 && e.shiftKey)) && director.pan(e.movementX, e.movementY)) {
      if (!panning) {
        panning = true;
        press = null;
        controls.turning = true;
        attention.drop();
      }
      e.stopImmediatePropagation();
      return;
    }
    if (e.buttons & 1) {
      if (press && Math.hypot(e.clientX - press.x, e.clientY - press.y) > press.slack) {
        press = null;
        controls.turning = true;
        attention.drop();
        director.moved();
      }
      if (director.drag(e.movementX, e.movementY)) e.stopImmediatePropagation();
      return;
    }
    if (e.pointerType === 'touch') return;
    cursor = { x: e.clientX, y: e.clientY };
    if (Math.hypot(e.clientX - pressed.x, e.clientY - pressed.y) > MOVED_ON_PX) attention.movedOn();
    void refreshHover();
  }, true);

  const lift = (e: PointerEvent) => {
    touches.delete(e.pointerId);
    // The finger left after a pinch must not swing the camera.
    if (touches.size === 0) {
      pinch = null;
      panning = false;
      controls.turning = false;
    }
  };
  canvas.addEventListener('pointerup', (e) => {
    lift(e);
    const done = press;
    press = null;
    if (!done || done.id !== e.pointerId || e.timeStamp - done.t > CLICK_MS) return;
    if (!controls.visible && e.pointerType === 'touch') {
      controls.setVisible(true);
      return;
    }
    if (!controls.visible) {
      controls.showWayBack();
      return;
    }
    // Fingers have no Escape: a tap beside a panel or card puts it away and does nothing else.
    if (e.pointerType === 'touch' && controls.dismiss()) return;
    /** Whether the click moves this part. On the way somewhere, or in the entrance, it only stops the camera. */
    const moves = (target: TargetName | null): target is TargetName => done.calm && controls.answers(target);
    // A click that moves something sets no focus, nor does one that closes a card. A finger has not pointed at anything before.
    const isFinger = e.pointerType === 'touch';
    const look = () => { if (!controls.fact) void app.focus?.at([e.clientX / canvas.clientWidth, e.clientY / canvas.clientHeight]); };
    // The part has moved away from under the cursor and is still outlined: the same place takes it back.
    const isSamePlace = Math.hypot(e.clientX - answered.x, e.clientY - answered.y) <= MOVED_ON_PX;
    const again = isSamePlace && !isKeyOfCar(attention.returning) ? attention.returning : null;
    if (!isFinger && !moves(again ?? attention.over)) look();
    void (moves(again) ? Promise.resolve(again) : clicked(e.clientX, e.clientY)).then((target) => {
      if (moves(target)) {
        if (isKeyOfCar(target) || target !== answered.target || e.timeStamp - answered.t > DOUBLE_MS) {
          answered = { target, t: e.timeStamp, x: e.clientX, y: e.clientY };
          controls.activate(target);
        }
        if (controls.fact) controls.openFact(null);
      } else {
        if (isFinger) look();
        // It brings the part's button up.
        attention.tap(target);
        if (!target && controls.fact) controls.openFact(null);
      }
      controls.changed();
      if (cursor) void refreshHover();
    });
  });
  canvas.addEventListener('pointercancel', (e) => {
    lift(e);
    press = null;
  });
  canvas.addEventListener('pointerleave', () => {
    cursor = null;
    attention.over = null;
  });
  canvas.addEventListener('dblclick', () => {
    if (!controls.visible) controls.setVisible(true);
    else director.recentre();
  });
  canvas.addEventListener('contextmenu', (e) => e.preventDefault());

  addEventListener('wheel', (e) => {
    if (e.target !== canvas) return;
    if (director.wheel(e.deltaY)) {
      e.preventDefault();
      e.stopImmediatePropagation();
    } else director.moved();
  }, { capture: true, passive: false });

  controls.refreshHover = () => { if (cursor) void refreshHover(); };
  controls.releasePointers = () => {
    touches.clear();
    press = null;
    pinch = null;
    panning = false;
    controls.turning = false;
  };
}
