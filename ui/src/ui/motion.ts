import { cubicOut, quintOut } from 'svelte/easing';
import { crossfade, type TransitionConfig } from 'svelte/transition';

const calm = () => matchMedia('(prefers-reduced-motion: reduce)').matches;

export function backOut(t: number) {
  const s = 1.9;
  return 1 + (s + 1) * (t - 1) ** 3 + s * (t - 1) ** 2;
}

interface Move {
  delay?: number;
  duration?: number;
  x?: number;
  y?: number;
  scale?: number;
  tilt?: number;
  pop?: boolean;
}

export function rise(_: Element, { delay = 0, duration = 280, x = 0, y = 14, scale = 0.96, tilt = 0, pop = false }: Move = {}): TransitionConfig {
  if (calm()) return { duration: 0 };
  const ease = pop ? backOut : quintOut;
  return {
    delay,
    duration,
    easing: (t) => t,
    css: (t) => {
      const e = ease(t);
      const u = 1 - e;
      return `opacity:${Math.min(1, t * 2.2)};transform:translate(${x * u}px,${y * u}px) scale(${1 - (1 - scale) * u}) rotate(${tilt * u}deg)`;
    },
  };
}

export function leave(_: Element, { duration = 170, delay = 0, x = 0, y = -10, scale = 0.96, tilt = 0 }: Move = {}): TransitionConfig {
  if (calm()) return { duration: 0 };
  return {
    delay,
    duration,
    easing: cubicOut,
    css: (t, u) => `opacity:${t};transform:translate(${x * u}px,${y * u}px) scale(${1 - (1 - scale) * u}) rotate(${tilt * u}deg)`,
  };
}

export const flipTime = () => (calm() ? 0 : 280);

export const [sendAsk, receiveAsk] = crossfade({
  duration: () => (calm() ? 0 : 290),
  easing: quintOut,
  fallback: (node) => rise(node, { pop: true, scale: 0.8, y: 0 }),
});
