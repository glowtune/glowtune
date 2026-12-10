// A floating panel you can drag by its handle (a menu over the scene, so you
// can see what changes behind it). Where you put it is remembered per name.
// The panel places itself with `translate: var(--dx) var(--dy)` (or adds them
// to its own translate); double-click the handle to put it back.

type Opts = { name: string; handle: string };

export function movable(node: HTMLElement, opts: Opts) {
  const key = `glowtune.menuAt.${opts.name}`;
  let dx = 0;
  let dy = 0;
  try {
    const v = JSON.parse(localStorage.getItem(key) ?? "null");
    if (v && Number.isFinite(v.x) && Number.isFinite(v.y)) {
      dx = v.x;
      dy = v.y;
    }
  } catch {}
  let from: { x: number; y: number; dx: number; dy: number } | null = null;

  const apply = () => {
    node.style.setProperty("--dx", `${dx}px`);
    node.style.setProperty("--dy", `${dy}px`);
  };
  const save = () => {
    try {
      localStorage.setItem(key, JSON.stringify({ x: Math.round(dx), y: Math.round(dy) }));
    } catch {}
  };
  // Keep the panel's top (its handle) on the screen, whatever the screen size.
  const keepOnScreen = () => {
    const r = node.getBoundingClientRect();
    const keep = 56;
    let ox = 0;
    let oy = 0;
    if (r.right < keep) ox = keep - r.right;
    else if (r.left > innerWidth - keep) ox = innerWidth - keep - r.left;
    if (r.top < 0) oy = -r.top;
    else if (r.top > innerHeight - keep) oy = innerHeight - keep - r.top;
    if (ox || oy) {
      dx += ox;
      dy += oy;
      apply();
    }
  };
  const onHandle = (e: Event) => {
    const t = e.target as Element | null;
    return !!t?.closest(opts.handle) && !t.closest("button, input, a, select");
  };

  function down(e: PointerEvent) {
    if (e.button !== 0 || !onHandle(e)) return;
    e.preventDefault();
    node.setPointerCapture(e.pointerId);
    from = { x: e.clientX, y: e.clientY, dx, dy };
    node.classList.add("dragging");
  }
  function move(e: PointerEvent) {
    if (!from) return;
    dx = from.dx + e.clientX - from.x;
    dy = from.dy + e.clientY - from.y;
    apply();
  }
  function up() {
    if (!from) return;
    from = null;
    node.classList.remove("dragging");
    keepOnScreen();
    save();
  }
  function reset(e: MouseEvent) {
    if (!onHandle(e)) return;
    dx = 0;
    dy = 0;
    apply();
    save();
  }

  apply();
  requestAnimationFrame(keepOnScreen);
  node.addEventListener("pointerdown", down);
  node.addEventListener("pointermove", move);
  node.addEventListener("pointerup", up);
  node.addEventListener("pointercancel", up);
  node.addEventListener("dblclick", reset);
  return {
    destroy() {
      node.removeEventListener("pointerdown", down);
      node.removeEventListener("pointermove", move);
      node.removeEventListener("pointerup", up);
      node.removeEventListener("pointercancel", up);
      node.removeEventListener("dblclick", reset);
    },
  };
}
