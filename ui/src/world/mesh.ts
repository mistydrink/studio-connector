import { cross, hex, minus, unit, type V3 } from './math';

export const STRIDE = 16;

export const Mat = { plain: 0, inner: 1, water: 2, lamp: 3, bright: 4, leaf: 5, coin: 6, boat: 7, person: 8, link: 9 } as const;

export interface Birth {
  at: number;
  track: number;
  spot: V3;
  size: number;
}

export interface Look {
  at: number;
  track: number;
  mat: number;
  seed: number;
  pivot: V3 | null;
}

export class Mesh {
  data: number[] = [];
  births: Birth[] = [];
  look: Look = { at: 0, track: 0, mat: 0, seed: 0, pivot: null };
  along: ((p: V3) => number) | null = null;

  with(look: Partial<Look>, draw: () => void) {
    const old = this.look;
    this.look = { ...old, ...look };
    draw();
    this.look = old;
  }

  tri(a: V3, b: V3, c: V3, n: V3, k: V3, pivot: V3) {
    const { at, track, mat, seed } = this.look;
    const v = this.look.pivot ?? pivot;
    for (const p of [a, b, c]) this.data.push(...p, ...n, ...k, at, mat, track, this.along ? this.along(p) : seed, ...v);
  }

  quad(a: V3, b: V3, c: V3, d: V3, k: V3, pivot: V3) {
    const n = unit(cross(minus(b, a), minus(c, a)));
    this.tri(a, b, c, n, k, pivot);
    this.tri(a, c, d, n, k, pivot);
  }

  born(spot: V3, size: number) {
    if (this.look.at > 0 && this.look.mat !== Mat.link) this.births.push({ at: this.look.at, track: this.look.track, spot, size });
  }

  box(x: number, y: number, z: number, w: number, d: number, h: number, color: string) {
    const k = hex(color);
    const X = x + w, Y = y + d, Z = z + h;
    const v: V3 = [x + w / 2, y + d / 2, z];
    this.born(v, Math.max(w, d));
    this.quad([x, y, Z], [X, y, Z], [X, Y, Z], [x, Y, Z], k, v);
    this.quad([x, Y, z], [X, Y, z], [X, Y, Z], [x, Y, Z], k, v);
    this.quad([X, y, z], [x, y, z], [x, y, Z], [X, y, Z], k, v);
    this.quad([X, Y, z], [X, y, z], [X, y, Z], [X, Y, Z], k, v);
    this.quad([x, y, z], [x, Y, z], [x, Y, Z], [x, y, Z], k, v);
  }

  tile(x: number, y: number, z: number, w: number, d: number, h: number, color: string, bounds: [number, number, number, number]) {
    const k = hex(color);
    const X = x + w, Y = y + d, Z = z + h;
    const v: V3 = [x + w / 2, y + d / 2, z];
    const side = (open: boolean, a: V3, b: V3, c: V3, e: V3) => this.with({ mat: open ? this.look.mat : Mat.inner }, () => this.quad(a, b, c, e, k, v));
    this.quad([x, y, Z], [X, y, Z], [X, Y, Z], [x, Y, Z], k, v);
    side(Y >= bounds[3], [x, Y, z], [X, Y, z], [X, Y, Z], [x, Y, Z]);
    side(y <= bounds[1], [X, y, z], [x, y, z], [x, y, Z], [X, y, Z]);
    side(X >= bounds[2], [X, Y, z], [X, y, z], [X, y, Z], [X, Y, Z]);
    side(x <= bounds[0], [x, y, z], [x, Y, z], [x, Y, Z], [x, y, Z]);
  }

  gable(x: number, y: number, z: number, w: number, d: number, h: number, color: string) {
    const k = hex(color);
    const X = x + w, Y = y + d, m = y + d / 2, Z = z + h;
    const v: V3 = [x + w / 2, m, z];
    this.quad([x, Y, z], [X, Y, z], [X, m, Z], [x, m, Z], k, v);
    this.quad([X, y, z], [x, y, z], [x, m, Z], [X, m, Z], k, v);
    const e = k.map((c) => c * 0.8) as V3;
    this.tri([X, Y, z], [X, y, z], [X, m, Z], [1, 0, 0], e, v);
    this.tri([x, y, z], [x, Y, z], [x, m, Z], [-1, 0, 0], e, v);
  }

  slope(x: number, y: number, z: number, w: number, d: number, drop: number, thick: number, color: string) {
    const k = hex(color);
    const X = x + w, Y = y + d;
    const v: V3 = [x + w / 2, y + d / 2, z - drop];
    this.born(v, w);
    const a: V3 = [x, y, z], b: V3 = [X, y, z], c: V3 = [X, Y, z - drop], e: V3 = [x, Y, z - drop];
    const down = (p: V3): V3 => [p[0], p[1], p[2] - thick];
    this.quad(a, b, c, e, k, v);
    this.quad(down(e), down(c), down(b), down(a), k, v);
    this.quad(e, c, down(c), down(e), k, v);
    this.quad(b, a, down(a), down(b), k, v);
    this.quad(c, b, down(b), down(c), k, v);
    this.quad(a, e, down(e), down(a), k, v);
  }

  cyl(cx: number, cy: number, z: number, r: number, h: number, color: string, n = 20, r2 = r) {
    const k = hex(color);
    const v: V3 = [cx, cy, z];
    this.born(v, r * 2);
    for (let i = 0; i < n; i++) {
      const a = (i / n) * 6.2832, b = ((i + 1) / n) * 6.2832;
      const p = [Math.cos(a), Math.sin(a)], q = [Math.cos(b), Math.sin(b)];
      this.quad([cx + p[0] * r, cy + p[1] * r, z], [cx + q[0] * r, cy + q[1] * r, z], [cx + q[0] * r2, cy + q[1] * r2, z + h], [cx + p[0] * r2, cy + p[1] * r2, z + h], k, v);
      this.tri([cx, cy, z + h], [cx + p[0] * r2, cy + p[1] * r2, z + h], [cx + q[0] * r2, cy + q[1] * r2, z + h], [0, 0, 1], k, v);
    }
  }

  coin(cx: number, cy: number, cz: number, r: number, w: number, color: string) {
    const k = hex(color), n = 18;
    const v: V3 = [cx, cy, cz];
    this.born([cx, cy, cz - r], r * 2);
    const edge = k.map((c) => c * 0.7) as V3;
    for (let i = 0; i < n; i++) {
      const a = (i / n) * 6.2832, b = ((i + 1) / n) * 6.2832;
      const p = [Math.cos(a) * r, Math.sin(a) * r], q = [Math.cos(b) * r, Math.sin(b) * r];
      this.quad([cx + p[0], cy + w, cz + p[1]], [cx + p[0], cy - w, cz + p[1]], [cx + q[0], cy - w, cz + q[1]], [cx + q[0], cy + w, cz + q[1]], edge, v);
      this.tri([cx, cy + w, cz], [cx + q[0], cy + w, cz + q[1]], [cx + p[0], cy + w, cz + p[1]], [0, 1, 0], k, v);
      this.tri([cx, cy - w, cz], [cx + p[0], cy - w, cz + p[1]], [cx + q[0], cy - w, cz + q[1]], [0, -1, 0], k, v);
    }
  }

  blob(cx: number, cy: number, cz: number, r: number, color: string, random: () => number) {
    const k0 = hex(color), A = 7, B = 5;
    const v: V3 = [cx, cy, cz];
    const pt = (i: number, j: number): V3 => {
      const u = (((i % A) + (j % 2) * 0.5) / A) * 6.2832, w = (j / B) * 3.14159;
      const q = r * (1 + 0.1 * Math.sin((i % A) * 2.7 + j * 1.9 + cx));
      return [cx + Math.sin(w) * Math.cos(u) * q, cy + Math.sin(w) * Math.sin(u) * q, cz + Math.cos(w) * q * 0.92];
    };
    for (let j = 0; j < B; j++) for (let i = 0; i < A; i++) {
      const a = pt(i, j), b = pt(i + 1, j), e = pt(i, j + 1), d = pt(i + 1, j + 1);
      const s = 0.88 + 0.24 * random();
      const k = k0.map((c) => c * s) as V3;
      const face = (p: V3, q: V3, t: V3) => {
        let n = unit(cross(minus(q, p), minus(t, p)));
        const m = [(p[0] + q[0] + t[0]) / 3 - cx, (p[1] + q[1] + t[1]) / 3 - cy, (p[2] + q[2] + t[2]) / 3 - cz];
        if (n[0] * m[0] + n[1] * m[1] + n[2] * m[2] < 0) n = n.map((c) => -c) as V3;
        this.tri(p, q, t, n, k, v);
      };
      if (j > 0) face(a, b, d);
      if (j < B - 1 || j === 0) face(a, d, e);
    }
  }
}
