import type { Session } from '../session.svelte';
import type { V3 } from '../world/math';

export function pin(session: Session, at: () => V3, turned = false, tall = 0) {
  return (node: HTMLElement) => {
    const w = session.world;
    if (!w?.ok) return;
    const place = () => {
      const spot = at();
      const [x, y, depth] = w.project(spot);
      node.style.transform = `translate3d(${x.toFixed(1)}px,${y.toFixed(1)}px,0)`;
      node.style.visibility = depth > 0 ? 'visible' : 'hidden';
      if (!turned) {
        node.style.opacity = String(Math.min(1, Math.max(0, (y - 90) / 30)));
        node.style.setProperty('--room', `${y - 72 - tall}px`);
        return;
      }
      const [a, b, c] = spot;
      const p = w.project([a - 20, b, c]), q = w.project([a + 20, b, c]);
      const angle = Math.atan2(p[1] - q[1], p[0] - q[0]);
      const wide = Math.hypot(p[0] - q[0], p[1] - q[1]);
      node.style.setProperty('--turn', `${Math.abs(angle) > Math.PI / 2 ? angle + Math.PI : angle}rad`);
      node.style.setProperty('--size', String(Math.min(2.4, wide / 62)));
      node.style.opacity = Math.sin(w.cam.yaw) > 0.12 && wide > 24 ? '1' : '0';
    };
    place();
    w.onFrame.add(place);
    return () => w.onFrame.delete(place);
  };
}
