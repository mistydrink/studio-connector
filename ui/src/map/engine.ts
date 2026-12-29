import type { Edge, Graph, Node } from './graph';

export interface Inset {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

interface Body {
  node: Node;
  el: HTMLElement | null;
  x: number;
  y: number;
  vx: number;
  vy: number;
  s: number;
  vs: number;
  wait: number;
  shake: number;
  phase: number;
  gone: boolean;
}

interface Branch {
  edge: Edge;
  grow: number;
  glow: number;
  cold: number;
  dim: number;
  ax: number;
  ay: number;
  bend: number;
  vb: number;
  swell: number;
  gone: boolean;
  wait: number;
  phase: number;
}

interface Pulse {
  path: string[];
  leg: number;
  k: number;
  color: string;
  size: number;
  speed: number;
  trail: [number, number][];
  arrive: (id: string, last: boolean) => void;
}

interface Ring {
  x: number;
  y: number;
  age: number;
  life: number;
  reach: number;
  force: number;
  color: string;
  hit: Set<string>;
}

interface Spark {
  x: number;
  y: number;
  vx: number;
  vy: number;
  age: number;
  life: number;
  size: number;
  color: string;
}

type Point = [number, number];

const clamp = (v: number, a: number, b: number) => Math.max(a, Math.min(b, v));
const chase = (from: number, to: number, rate: number, dt: number) => to + (from - to) * Math.exp(-rate * dt);
const rgb = (c: string) => [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16));
const mix = (a: string, b: string, k: number) => {
  const p = rgb(a), q = rgb(b);
  return `#${p.map((v, i) => Math.round(v + (q[i] - v) * k).toString(16).padStart(2, '0')).join('')}`;
};
const BASE = '#3c3f48';
const PAGE = '#111214';
const ICE = '#7f93a8';
const STEPS = 26;

export class MapEngine {
  cam = { x: 0, y: 300, k: 0.8 };
  time = 0;
  spot: string[] | null = null;
  onFrame: (dt: number) => void = () => {};
  onGrab: () => void = () => {};
  private bodies = new Map<string, Body>();
  private branches = new Map<string, Branch>();
  private pulses: Pulse[] = [];
  private rings: Ring[] = [];
  private sparks: Spark[] = [];
  private ctx: CanvasRenderingContext2D;
  private stage: HTMLElement | null = null;
  private raf = 0;
  private last = 0;
  private W = 1;
  private H = 1;
  private inset: Inset = { left: 0, top: 0, right: 0, bottom: 0 };
  private flight: { from: { x: number; y: number; k: number }; to: { x: number; y: number; k: number }; age: number; life: number; dip: number } | null = null;
  private goal: { ids: string[]; most: number } = { ids: [], most: 1.1 };
  private graph: Graph = { nodes: [], edges: [], wide: 1, tall: 1 };
  private mouse = { x: -9999, y: -9999, on: false };
  private pan: { x: number; y: number; moved: number } | null = null;
  private glide = { x: 0, y: 0 };
  private held: { id: string; dx: number; dy: number; x: number; y: number; moved: boolean } | null = null;
  private frozen = false;
  private tempo = 1;
  private first = true;
  private free = true;

  constructor(private canvas: HTMLCanvasElement, readonly calm: boolean) {
    this.ctx = canvas.getContext('2d')!;
    this.raf = requestAnimationFrame(this.loop);
  }

  destroy() {
    cancelAnimationFrame(this.raf);
  }

  attachStage(el: HTMLElement) {
    this.stage = el;
  }

  attach(id: string, el: HTMLElement) {
    const b = this.bodies.get(id);
    if (b) b.el = el;
    this.place();
  }

  set(graph: Graph, frozen: boolean) {
    this.frozen = frozen;
    const resized = graph.wide !== this.graph.wide || graph.tall !== this.graph.tall;
    this.graph = graph;
    const ids = new Set(graph.nodes.map((n) => n.id));
    for (const id of this.bodies.keys()) if (!ids.has(id)) this.bodies.delete(id);
    const order = { boss: 0, agent: 0.25, task: 0.5, group: 0.72, part: 0.82 };
    let i = 0;
    for (const n of graph.nodes) {
      const old = this.bodies.get(n.id);
      if (old) {
        if (n.lit && !old.node.lit && !this.calm) old.vs += 2.4;
        old.node = n;
        continue;
      }
      const parent = this.bodies.get(graph.edges.find((e) => e.to === n.id)?.from ?? '');
      const from = parent && n.kind !== 'part' && n.kind !== 'group' ? parent : { x: n.x, y: n.y + 60 };
      this.bodies.set(n.id, {
        node: n, el: null, x: this.calm ? n.x : from.x, y: this.calm ? n.y : from.y, vx: 0, vy: 0, s: this.calm ? 1 : 0, vs: 0,
        wait: this.calm ? 0 : this.first ? order[n.kind] + (i++ % 12) * 0.045 : 0, shake: 0, phase: i * 1.7, gone: false,
      });
    }
    const live = new Set(graph.edges.map((e) => e.id));
    for (const b of this.branches.values()) b.gone = !live.has(b.edge.id);
    for (const e of graph.edges) {
      const old = this.branches.get(e.id);
      if (old) {
        if (old.edge.from !== e.from && !this.calm) old.vb += 900;
        old.edge = e;
        continue;
      }
      const a = this.bodies.get(e.from), n = this.bodies.get(e.to);
      this.branches.set(e.id, {
        edge: e, grow: this.calm ? 1 : 0, glow: this.calm && e.lit ? 1 : 0, cold: 0, dim: 0, ax: a?.x ?? 0, ay: a?.y ?? 0, bend: 0, vb: 0, swell: 0, gone: false,
        wait: this.first ? (n?.wait ?? 0) + (e.thin ? 0.5 : 0) : 0, phase: this.branches.size * 0.9,
      });
    }
    if (this.first) {
      this.first = false;
      this.resize();
      Object.assign(this.cam, this.fit());
      if (!this.calm) {
        const end = { ...this.cam };
        this.cam.k *= 1.7;
        this.cam.y = 40;
        this.fly(end, 1.7, 0);
      }
    } else if (resized && this.free) this.fly(this.fit(), 0.7, 0);
  }

  focus(ids: string[], inset: Inset, most = 1.05) {
    this.goal = { ids, most };
    this.inset = inset;
    this.free = true;
    if (this.first) return;
    const to = this.fit();
    this.fly(to, 0.95, Math.min(0.28, Math.hypot(to.x - this.cam.x, to.y - this.cam.y) / 1600));
  }

  send(path: string[], color: string, size: number, arrive: Pulse['arrive'] = () => {}, speed = 780) {
    if (this.calm || path.some((id) => !this.bodies.has(id))) return;
    if (this.pulses.length > 60) return;
    this.pulses.push({ path, leg: 0, k: 0, color, size, speed, trail: [], arrive });
  }

  kick(id: string, power = 4) {
    const b = this.bodies.get(id);
    if (b && !this.calm) b.vs += power;
  }

  push(id: string, vx: number, vy: number) {
    const b = this.bodies.get(id);
    if (!b || this.calm) return;
    b.vx += vx;
    b.vy += vy;
  }

  shake(id: string) {
    const b = this.bodies.get(id);
    if (b && !this.calm) b.shake = 1;
  }

  ring(id: string, color: string, reach: number, force: number, life = 0.9) {
    const b = this.bodies.get(id);
    if (b && !this.calm) this.rings.push({ x: b.x, y: b.y, age: 0, life, reach, force, color, hit: new Set() });
  }

  burst(id: string, color: string, n: number, power = 420) {
    const b = this.bodies.get(id);
    if (!b || this.calm) return;
    for (let i = 0; i < n && this.sparks.length < 700; i++) {
      const a = Math.random() * 6.283, v = power * (0.25 + Math.random());
      this.sparks.push({ x: b.x + Math.cos(a) * b.node.w * 0.4, y: b.y + Math.sin(a) * b.node.h * 0.4, vx: Math.cos(a) * v, vy: Math.sin(a) * v - 120, age: 0, life: 0.5 + Math.random() * 0.7, size: 2 + Math.random() * 3.5, color });
    }
  }

  private fit() {
    const { left, top, right, bottom } = this.inset;
    const w = Math.max(120, this.W - left - right), h = Math.max(120, this.H - top - bottom);
    const chosen = this.goal.ids.length ? this.graph.nodes.filter((n) => this.goal.ids.includes(n.id)) : this.graph.nodes;
    const list = chosen.length ? chosen : this.graph.nodes;
    const x0 = Math.min(...list.map((n) => n.x - n.w / 2)), x1 = Math.max(...list.map((n) => n.x + n.w / 2));
    const y0 = Math.min(...list.map((n) => n.y - n.h / 2)), y1 = Math.max(...list.map((n) => n.y + n.h / 2));
    const k = clamp(Math.min(w / (x1 - x0 + 24), h / (y1 - y0 + 24)), 0.25, this.goal.most);
    return { x: (x0 + x1) / 2 - (left + w / 2 - this.W / 2) / k, y: (y0 + y1) / 2 - (top + h / 2 - this.H / 2) / k, k };
  }

  private fly(to: { x: number; y: number; k: number }, life: number, dip: number) {
    this.glide = { x: 0, y: 0 };
    if (this.calm) {
      this.cam = { ...to };
      return;
    }
    this.flight = { from: { ...this.cam }, to, age: 0, life, dip };
  }

  private resize() {
    const w = this.canvas.clientWidth || innerWidth, h = this.canvas.clientHeight || innerHeight;
    if (w === this.W && h === this.H) return;
    this.W = w;
    this.H = h;
    const d = Math.min(2, devicePixelRatio || 1);
    this.canvas.width = Math.round(w * d);
    this.canvas.height = Math.round(h * d);
    if (!this.first && this.free) {
      this.flight = null;
      this.cam = this.fit();
    }
  }

  private loop = (now: number) => {
    this.raf = requestAnimationFrame(this.loop);
    const gap = now - this.last;
    if (this.last && !document.hasFocus() && !this.pulses.length && !this.rings.length && !this.flight && gap < 40) return;
    const dt = this.last ? Math.min(0.05, gap / 1000) : 0.016;
    this.last = now;
    this.onFrame(this.last ? Math.min(0.1, gap / 1000) : 0.016);
    this.resize();
    this.step(dt);
    this.place();
    this.draw();
  };

  private step(dt: number) {
    this.tempo = chase(this.tempo, this.frozen || this.calm ? 0 : 1, 5, dt);
    this.time += dt * this.tempo;
    if (this.flight) {
      const f = this.flight;
      f.age += dt;
      const t = Math.min(1, f.age / f.life), e = t < 0.5 ? 8 * t ** 4 : 1 - (-2 * t + 2) ** 4 / 2;
      this.cam.k = f.from.k * (f.to.k / f.from.k) ** e * (1 - f.dip * Math.sin(e * Math.PI));
      this.cam.x = f.from.x + (f.to.x - f.from.x) * e;
      this.cam.y = f.from.y + (f.to.y - f.from.y) * e;
      if (t >= 1) this.flight = null;
    } else if (!this.pan) {
      this.cam.x += this.glide.x * dt;
      this.cam.y += this.glide.y * dt;
      this.glide.x *= Math.exp(-5 * dt);
      this.glide.y *= Math.exp(-5 * dt);
    }
    if (this.calm) {
      for (const b of this.bodies.values()) if (this.held?.id !== b.node.id) [b.x, b.y, b.s] = [b.node.x, b.node.y, 1];
      for (const [id, b] of this.branches) {
        if (b.gone) this.branches.delete(id);
        b.glow = b.edge.lit ? 1 : 0;
        b.cold = b.edge.frozen ? 1 : 0;
        b.dim = this.dimmed(b) ? 1 : 0;
        const a = this.bodies.get(b.edge.from);
        if (a) [b.ax, b.ay] = [a.x, a.y];
      }
      return;
    }
    const [mx, my] = this.world(this.mouse.x, this.mouse.y);
    const slices = Math.ceil(dt / 0.012), h = dt / slices;
    for (let q = 0; q < slices; q++) for (const b of this.bodies.values()) {
      if (b.wait > 0) {
        b.wait -= h;
        continue;
      }
      b.vs += ((1 - b.s) * 330 - b.vs * 17) * h;
      b.s = Math.max(0, b.s + b.vs * h);
      if (this.held?.id === b.node.id && this.held.moved) continue;
      const loose = b.node.kind === 'group' ? 0 : b.node.frozen ? 0 : b.node.kind === 'part' ? 0.8 : 2.4;
      let tx = b.node.x + Math.sin(this.time * 0.7 + b.phase) * loose, ty = b.node.y + Math.cos(this.time * 0.9 + b.phase * 1.3) * loose;
      const up = this.branches.get(b.node.id);
      const parent = up && this.bodies.get(up.edge.from);
      if (parent) {
        tx += (parent.x - parent.node.x) * 0.34;
        ty += (parent.y - parent.node.y) * 0.34;
      }
      const dx = mx - b.x, dy = my - b.y, near = Math.hypot(dx, dy);
      if (this.mouse.on && b.node.kind !== 'group' && near < 150) {
        const pull = (1 - near / 150) * 7;
        tx += (dx / (near || 1)) * pull;
        ty += (dy / (near || 1)) * pull;
      }
      b.vx += ((tx - b.x) * 150 - b.vx * 14) * h;
      b.vy += ((ty - b.y) * 150 - b.vy * 14) * h;
      b.x += b.vx * h;
      b.y += b.vy * h;
    }
    for (const b of this.bodies.values()) b.shake = Math.max(0, b.shake - dt * 1.9);
    for (const [id, b] of this.branches) {
      if (b.wait > 0) {
        b.wait -= dt;
        continue;
      }
      b.grow = clamp(b.grow + (b.gone ? -dt * 4 : dt * 2.4), 0, 1);
      if (b.gone && b.grow <= 0) {
        this.branches.delete(id);
        continue;
      }
      b.glow = clamp(b.glow + (b.edge.lit && b.grow > 0.6 ? 2 : -2.4) * dt, 0, 1);
      b.cold = chase(b.cold, b.edge.frozen ? 1 : 0, 6, dt);
      b.dim = chase(b.dim, this.dimmed(b) ? 1 : 0, 9, dt);
      b.swell = chase(b.swell, 0, 5, dt);
      const a = this.bodies.get(b.edge.from), n = this.bodies.get(b.edge.to);
      if (a) {
        const rate = Math.hypot(a.x - b.ax, a.y - b.ay) > 40 ? 9 : 60;
        b.ax = chase(b.ax, a.x, rate, dt);
        b.ay = chase(b.ay, a.y, rate, dt);
      }
      const drag = ((n?.vx ?? 0) + (a?.vx ?? 0)) * -0.05;
      b.vb += ((drag - b.bend) * 170 - b.vb * 9) * dt;
      b.bend = clamp(b.bend + b.vb * dt, -120, 120);
    }
    this.stepPulses(dt);
    for (const r of this.rings) {
      r.age += dt;
      const reach = this.reach(r);
      for (const b of this.bodies.values()) {
        const dx = b.x - r.x, dy = b.y - r.y, d = Math.hypot(dx, dy);
        if (d > reach || r.hit.has(b.node.id)) continue;
        r.hit.add(b.node.id);
        const f = r.force * (1 - d / (r.reach * 1.25));
        if (d > 1) {
          b.vx += (dx / d) * f;
          b.vy += (dy / d) * f;
        }
        b.vs += f * 0.006;
      }
    }
    this.rings = this.rings.filter((r) => r.age < r.life);
    for (const s of this.sparks) {
      s.age += dt;
      s.vx *= Math.exp(-2.4 * dt);
      s.vy = s.vy * Math.exp(-2.4 * dt) + 520 * dt;
      s.x += s.vx * dt;
      s.y += s.vy * dt;
    }
    this.sparks = this.sparks.filter((s) => s.age < s.life);
  }

  private dimmed(b: Branch) {
    return !!this.spot && !this.spot.includes(this.bodies.get(b.edge.to)?.node.agent ?? '');
  }

  private reach(r: Ring) {
    return r.reach * (1 - (1 - r.age / r.life) ** 2.4);
  }

  private stepPulses(dt: number) {
    for (const p of this.pulses) {
      const a = p.path[p.leg], b = p.path[p.leg + 1];
      const curve = this.between(a, b);
      if (!curve) {
        p.leg = p.path.length;
        continue;
      }
      const long = Math.hypot(curve[3][0] - curve[0][0], curve[3][1] - curve[0][1]) + 40;
      p.k += (dt * this.tempo * p.speed) / long;
      p.trail.unshift(this.point(curve, clamp(p.k, 0, 1)));
      if (p.trail.length > 13) p.trail.pop();
      const branch = this.branchOf(a, b);
      if (branch) branch.swell = Math.max(branch.swell, p.size / 7);
      if (p.k < 1) continue;
      p.k = 0;
      p.leg++;
      const last = p.leg >= p.path.length - 1;
      this.kick(b, last ? p.size * 0.55 : p.size * 0.25);
      p.arrive(b, last);
    }
    this.pulses = this.pulses.filter((p) => p.leg < p.path.length - 1);
  }

  private branchOf(a: string, b: string) {
    for (const e of this.branches.values()) if ((e.edge.from === a && e.edge.to === b) || (e.edge.from === b && e.edge.to === a)) return e;
    return undefined;
  }

  private between(a: string, b: string): Point[] | null {
    const branch = this.branchOf(a, b);
    if (branch) {
      const c = this.curve(branch);
      if (c) return branch.edge.from === a ? c : [...c].reverse();
    }
    const p = this.bodies.get(a), q = this.bodies.get(b);
    if (!p || !q) return null;
    const lift = Math.min(p.y, q.y) - 60 - Math.abs(p.x - q.x) * 0.12;
    return [[p.x, p.y], [p.x + (q.x - p.x) * 0.25, lift], [p.x + (q.x - p.x) * 0.75, lift], [q.x, q.y]];
  }

  private curve(b: Branch): Point[] | null {
    const n = this.bodies.get(b.edge.to), a = this.bodies.get(b.edge.from);
    if (!n || !a) return null;
    const x0 = b.ax, y0 = b.ay + a.node.h * 0.42 * a.s;
    const sway = b.bend + Math.sin(this.time * 1.1 + b.phase) * 3 * (1 - b.cold);
    if (b.edge.side && b.edge.from !== 'boss') {
      const x1 = n.x - n.node.w / 2 + 6, out = Math.min(x0, x1) - 34;
      return [[x0 - a.node.w * 0.42, b.ay + 14], [out + sway * 0.4, y0 + 24], [out + sway * 0.4, n.y - 10], [x1, n.y]];
    }
    const y1 = n.y - (n.node.h / 2) * n.s + 3;
    const mid = (y1 - y0) * 0.55;
    return [[x0, y0], [x0 + sway, y0 + mid], [n.x + sway, y1 - mid], [n.x, y1]];
  }

  private point(c: Point[], t: number): Point {
    const u = 1 - t, a = u * u * u, b = 3 * u * u * t, d = 3 * u * t * t, e = t * t * t;
    return [a * c[0][0] + b * c[1][0] + d * c[2][0] + e * c[3][0], a * c[0][1] + b * c[1][1] + d * c[2][1] + e * c[3][1]];
  }

  private place() {
    if (this.stage) this.stage.style.transform = `translate(${this.W / 2}px,${this.H / 2}px) scale(${this.cam.k}) translate(${-this.cam.x}px,${-this.cam.y}px)`;
    const [mx, my] = this.world(this.mouse.x, this.mouse.y);
    for (const b of this.bodies.values()) {
      if (!b.el) continue;
      const jolt = b.shake > 0 ? Math.sin(b.shake * 46) * b.shake * 13 : 0;
      b.el.style.transform = `translate(${(b.x - b.node.w / 2 + jolt).toFixed(2)}px,${(b.y - b.node.h / 2).toFixed(2)}px) scale(${b.s.toFixed(4)})`;
      if (b.node.kind === 'boss' || b.node.kind === 'agent') {
        const dx = mx - b.x, dy = my - b.y, d = Math.hypot(dx, dy) || 1;
        const look = this.mouse.on && !b.node.frozen && !this.calm ? Math.min(1, d / 120) : 0;
        b.el.style.setProperty('--ex', `${((dx / d) * look * 2.6).toFixed(2)}px`);
        b.el.style.setProperty('--ey', `${((dy / d) * look * 2).toFixed(2)}px`);
      }
    }
  }

  private draw() {
    const g = this.ctx, d = this.canvas.width / this.W, k = this.cam.k * d;
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.clearRect(0, 0, this.canvas.width, this.canvas.height);
    g.setTransform(k, 0, 0, k, this.canvas.width / 2 - this.cam.x * k, this.canvas.height / 2 - this.cam.y * k);
    g.lineCap = 'round';
    for (const pass of [true, false]) for (const b of this.branches.values()) if (b.edge.thin === pass) this.drawBranch(g, b);
    g.globalCompositeOperation = 'lighter';
    for (const p of this.pulses) {
      p.trail.forEach(([x, y], i) => {
        const f = 1 - i / p.trail.length;
        g.globalAlpha = f * f * 0.75;
        g.fillStyle = p.color;
        g.beginPath();
        g.arc(x, y, p.size * (0.3 + f * 0.7), 0, 6.283);
        g.fill();
      });
      if (!p.trail.length) continue;
      const [x, y] = p.trail[0];
      const glow = g.createRadialGradient(x, y, 0, x, y, p.size * 4.5);
      glow.addColorStop(0, p.color);
      glow.addColorStop(1, `${p.color}00`);
      g.globalAlpha = 0.5;
      g.fillStyle = glow;
      g.fillRect(x - p.size * 5, y - p.size * 5, p.size * 10, p.size * 10);
      g.globalAlpha = 1;
      g.fillStyle = '#ffffff';
      g.beginPath();
      g.arc(x, y, p.size * 0.55, 0, 6.283);
      g.fill();
    }
    for (const r of this.rings) {
      const f = 1 - r.age / r.life, reach = this.reach(r);
      g.strokeStyle = r.color;
      g.globalAlpha = f * 0.85;
      g.lineWidth = 2 + f * 14;
      g.beginPath();
      g.arc(r.x, r.y, reach, 0, 6.283);
      g.stroke();
      g.globalAlpha = f * 0.1;
      g.fillStyle = r.color;
      g.fill();
    }
    for (const s of this.sparks) {
      const f = 1 - s.age / s.life;
      g.globalAlpha = f;
      g.strokeStyle = s.color;
      g.lineWidth = s.size * f;
      g.beginPath();
      g.moveTo(s.x, s.y);
      g.lineTo(s.x - s.vx * 0.035, s.y - s.vy * 0.035);
      g.stroke();
    }
    g.globalAlpha = 1;
    g.globalCompositeOperation = 'source-over';
  }

  private drawBranch(g: CanvasRenderingContext2D, b: Branch) {
    const c = b.grow > 0 && this.curve(b);
    if (!c) return;
    const grow = 1 - (1 - b.grow) ** 3;
    const far = b.dim * 0.72;
    const color = mix(mix(b.edge.color, ICE, b.cold * 0.75), PAGE, far), base = mix(BASE, PAGE, far);
    if (b.edge.dashed) {
      g.setLineDash([2, 9]);
      g.lineDashOffset = -this.time * 26 * b.glow;
      g.lineWidth = b.edge.thin ? 2.2 : 3;
      g.strokeStyle = mix(base, color, b.glow * 0.8);
      g.beginPath();
      for (let i = 0; i <= STEPS; i++) {
        const [x, y] = this.point(c, (i / STEPS) * grow);
        if (i) g.lineTo(x, y);
        else g.moveTo(x, y);
      }
      g.stroke();
      g.setLineDash([]);
      return;
    }
    const thick = (b.edge.thin ? 3.4 : 9) * (1 + b.swell * 0.7), thinEnd = b.edge.thin ? 1.8 : 3.6;
    this.ribbon(g, c, 0, grow, thick, thinEnd, base);
    if (b.glow <= 0) return;
    this.ribbon(g, c, 0, grow * b.glow, thick, thinEnd, color);
    if (b.cold > 0.6) return;
    for (let i = 0; i < 3; i++) {
      const t = (this.time * 0.34 + i / 3 + b.phase) % 1;
      if (t > grow * b.glow) continue;
      const [x, y] = this.point(c, t);
      g.globalAlpha = Math.sin(t * Math.PI) * 0.85 * (1 - b.cold) * (1 - far);
      g.fillStyle = mix(color, '#ffffff', 0.7);
      g.beginPath();
      g.arc(x, y, (thick + (thinEnd - thick) * t) * 0.36, 0, 6.283);
      g.fill();
    }
    g.globalAlpha = 1;
  }

  private ribbon(g: CanvasRenderingContext2D, c: Point[], from: number, to: number, w0: number, w1: number, color: string) {
    const left: Point[] = [], right: Point[] = [];
    for (let i = 0; i <= STEPS; i++) {
      const t = from + (to - from) * (i / STEPS);
      const [x, y] = this.point(c, t), [p, q] = this.point(c, Math.min(1, t + 0.01)), [r, s] = this.point(c, Math.max(0, t - 0.01));
      const l = Math.hypot(p - r, q - s) || 1, w = (w0 + (w1 - w0) * t) / 2;
      const nx = (-(q - s) / l) * w, ny = ((p - r) / l) * w;
      left.push([x + nx, y + ny]);
      right.push([x - nx, y - ny]);
    }
    g.fillStyle = color;
    g.beginPath();
    left.forEach(([x, y], i) => (i ? g.lineTo(x, y) : g.moveTo(x, y)));
    for (const [x, y] of right.reverse()) g.lineTo(x, y);
    g.closePath();
    g.fill();
  }

  private world(x: number, y: number): Point {
    return [(x - this.W / 2) / this.cam.k + this.cam.x, (y - this.H / 2) / this.cam.k + this.cam.y];
  }

  down(e: PointerEvent, id: string | null) {
    if (e.button) return;
    if (id) {
      const b = this.bodies.get(id);
      const [x, y] = this.world(e.clientX, e.clientY);
      if (b) this.held = { id, dx: b.x - x, dy: b.y - y, x: e.clientX, y: e.clientY, moved: false };
    } else {
      this.pan = { x: e.clientX, y: e.clientY, moved: 0 };
      this.glide = { x: 0, y: 0 };
    }
  }

  move(e: PointerEvent) {
    this.mouse = { x: e.clientX, y: e.clientY, on: e.pointerType === 'mouse' };
    if (this.held) {
      const h = this.held, b = this.bodies.get(h.id);
      if (!h.moved && Math.hypot(e.clientX - h.x, e.clientY - h.y) < 5) return;
      h.moved = true;
      const [x, y] = this.world(e.clientX, e.clientY);
      if (b) {
        b.vx = b.vx * 0.6 + (x + h.dx - b.x) * 12;
        b.vy = b.vy * 0.6 + (y + h.dy - b.y) * 12;
        b.x = x + h.dx;
        b.y = y + h.dy;
      }
    } else if (this.pan) {
      const dx = e.clientX - this.pan.x, dy = e.clientY - this.pan.y;
      this.pan = { x: e.clientX, y: e.clientY, moved: this.pan.moved + Math.abs(dx) + Math.abs(dy) };
      if (this.pan.moved < 4) return;
      this.flight = null;
      this.free = false;
      this.onGrab();
      this.cam.x -= dx / this.cam.k;
      this.cam.y -= dy / this.cam.k;
      this.glide = { x: this.glide.x * 0.6 - (dx / this.cam.k) * 24, y: this.glide.y * 0.6 - (dy / this.cam.k) * 24 };
    }
  }

  up(): boolean {
    const dragged = !!this.held?.moved || (this.pan?.moved ?? 0) >= 4;
    this.held = null;
    this.pan = null;
    if (this.calm) this.glide = { x: 0, y: 0 };
    return dragged;
  }

  leave() {
    this.mouse.on = false;
  }

  wheel(e: WheelEvent) {
    e.preventDefault();
    this.flight = null;
    this.free = false;
    this.onGrab();
    const [x, y] = this.world(e.clientX, e.clientY);
    const k = clamp(this.cam.k * Math.exp(-e.deltaY * 0.0012), 0.3, 2.4);
    this.cam.x = x - (x - this.cam.x) * (this.cam.k / k);
    this.cam.y = y - (y - this.cam.y) * (this.cam.k / k);
    this.cam.k = k;
  }

  nudge(x: number, y: number) {
    this.flight = null;
    this.free = false;
    this.onGrab();
    if (this.calm) {
      this.cam.x += (x * 60) / this.cam.k;
      this.cam.y += (y * 60) / this.cam.k;
    } else {
      this.glide.x += (x * 420) / this.cam.k;
      this.glide.y += (y * 420) / this.cam.k;
    }
  }
}
