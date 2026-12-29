import type { V3 } from './math';

interface Spark {
  p: V3;
  v: V3;
  size: number;
  grow: number;
  color: V3;
  alpha: number;
  glow: boolean;
  life: number;
  age: number;
  fall: number;
  drag: number;
}

interface Flight {
  from: V3;
  to: () => V3;
  age: number;
  life: number;
  color: V3;
  land: () => void;
}

const MAX = 700;
export const SPARK_STRIDE = 9;

export class Sparks {
  private list: Spark[] = [];
  private flights: Flight[] = [];
  readonly out = new Float32Array(MAX * SPARK_STRIDE);
  count = 0;

  get busy() {
    return this.list.length > 0 || this.flights.length > 0;
  }

  add(s: Partial<Spark> & { p: V3 }) {
    if (this.list.length > MAX - 80) this.list.shift();
    this.list.push({ v: [0, 0, 0], size: 2, grow: 0, color: [1, 1, 1], alpha: 1, glow: false, life: 0.6, age: 0, fall: 0, drag: 2, ...s });
  }

  dust(at: V3, wide: number, strength = 1) {
    const n = Math.round(7 + wide * 0.5);
    for (let i = 0; i < n; i++) {
      const a = (i / n) * 6.283 + Math.random();
      const speed = (9 + Math.random() * 13) * strength;
      const r = Math.min(wide, 14) * 0.4;
      this.add({
        p: [at[0] + Math.cos(a) * r, at[1] + Math.sin(a) * r, at[2] + 0.8],
        v: [Math.cos(a) * speed, Math.sin(a) * speed, 4 + Math.random() * 8],
        size: 1.6 + Math.random() * 2, grow: 5, color: [0.86, 0.8, 0.7], alpha: 0.42, life: 0.45 + Math.random() * 0.35, drag: 5,
      });
    }
  }

  burst(at: V3, color: V3, n: number, power: number) {
    for (let i = 0; i < n; i++) {
      const a = Math.random() * 6.283, up = 0.35 + Math.random() * 0.9;
      const speed = power * (0.4 + Math.random() * 0.8);
      this.add({
        p: [...at], v: [Math.cos(a) * speed, Math.sin(a) * speed, up * power * 1.5],
        size: 1.6 + Math.random() * 2.4, color, glow: true, alpha: 1, life: 0.9 + Math.random() * 0.8, fall: 95, drag: 0.9,
      });
    }
  }

  fling(from: V3, to: () => V3, color: V3, land: () => void) {
    this.flights.push({ from, to, age: 0, life: 0.75, color, land });
  }

  step(dt: number, still: { p: V3; size: number; color: V3; alpha: number }[]) {
    for (const s of this.list) {
      s.age += dt;
      const k = Math.exp(-s.drag * dt);
      s.v[0] *= k;
      s.v[1] *= k;
      s.v[2] = s.v[2] * k - s.fall * dt;
      for (let i = 0; i < 3; i++) s.p[i] += s.v[i] * dt;
      if (s.fall && s.p[2] < 1.6 && s.v[2] < 0 && s.p[1] < 224) {
        s.p[2] = 1.6;
        s.v[2] *= -0.45;
      }
      s.size += s.grow * dt;
    }
    this.list = this.list.filter((s) => s.age < s.life);
    for (const f of this.flights) {
      f.age += dt;
      const k = Math.min(1, f.age / f.life), e = k * k * (3 - 2 * k);
      const to = f.to();
      const p = f.from.map((v, i) => v + (to[i] - v) * e) as V3;
      p[2] += Math.sin(k * Math.PI) * 38;
      this.add({ p, size: 9, color: f.color, glow: true, alpha: 1, life: 0.05, drag: 0 });
      this.add({ p: [...p], v: [(Math.random() - 0.5) * 8, (Math.random() - 0.5) * 8, 0], size: 4.5, grow: -6, color: f.color, glow: true, alpha: 0.75, life: 0.5 });
      if (k >= 1) f.land();
    }
    this.flights = this.flights.filter((f) => f.age < f.life);

    let n = 0;
    const push = (p: V3, size: number, color: V3, alpha: number, glow: boolean) => {
      if (n >= MAX || size <= 0) return;
      this.out.set([p[0], p[1], p[2], size, color[0], color[1], color[2], alpha, glow ? 1 : 0], n++ * SPARK_STRIDE);
    };
    for (const g of still) push(g.p, g.size, g.color, g.alpha, true);
    for (const s of this.list) push(s.p, s.size, s.color, s.alpha * (1 - s.age / s.life), s.glow);
    this.count = n;
  }
}
