export type V3 = [number, number, number];

export const mul = (a: Float32Array, b: Float32Array) => {
  const o = new Float32Array(16);
  for (let i = 0; i < 4; i++) for (let j = 0; j < 4; j++) {
    let s = 0;
    for (let k = 0; k < 4; k++) s += a[k * 4 + j] * b[i * 4 + k];
    o[i * 4 + j] = s;
  }
  return o;
};

export const dot = (a: V3, b: V3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const cross = (a: V3, b: V3): V3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
export const unit = (a: V3): V3 => {
  const l = Math.hypot(...a) || 1;
  return [a[0] / l, a[1] / l, a[2] / l];
};
export const minus = (a: V3, b: V3): V3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];

export const lookAt = (eye: V3, at: V3, up: V3) => {
  const f = unit(minus(at, eye));
  const r = unit(cross(f, up));
  const t = cross(r, f);
  return new Float32Array([r[0], t[0], -f[0], 0, r[1], t[1], -f[1], 0, r[2], t[2], -f[2], 0, -dot(r, eye), -dot(t, eye), dot(f, eye), 1]);
};

export const ortho = (w: number, h: number, n: number, f: number) =>
  new Float32Array([1 / w, 0, 0, 0, 0, 1 / h, 0, 0, 0, 0, -2 / (f - n), 0, 0, 0, -(f + n) / (f - n), 1]);

export const clamp = (v: number, a: number, b: number) => Math.max(a, Math.min(b, v));
export const chase = (from: number, to: number, rate: number, dt: number) => to + (from - to) * Math.exp(-rate * dt);
export const turn = (from: number, to: number, rate: number, dt: number) => {
  const d = Math.atan2(Math.sin(to - from), Math.cos(to - from));
  return from + d * (1 - Math.exp(-rate * dt));
};
export const hex = (c: string): V3 => [1, 3, 5].map((i) => Math.pow(parseInt(c.slice(i, i + 2), 16) / 255, 2.2)) as V3;
