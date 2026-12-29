import { chase, clamp, hex, turn, type V3 } from './math';
import { Mat, Mesh } from './mesh';

export interface PersonGoal {
  id: string;
  spot: V3;
  working: boolean;
  frozen: boolean;
  shirt: string;
  hair: string;
}

export function personMesh() {
  const m = new Mesh();
  const part = (seed: number, draw: () => void) => m.with({ mat: Mat.person, seed, pivot: [0, 0, 0] }, draw);
  part(1, () => m.box(-1.7, -0.9, 0, 1.5, 1.8, 3.4, '#39414f'));
  part(2, () => m.box(0.2, -0.9, 0, 1.5, 1.8, 3.4, '#39414f'));
  const dyed = (v: number, draw: () => void) => {
    const start = m.data.length;
    draw();
    for (let i = start; i < m.data.length; i += 16) m.data[i + 6] = v;
  };
  part(0, () => dyed(-1, () => m.box(-1.8, -1, 3.4, 3.6, 2, 3.6, '#ffffff')));
  part(3, () => {
    dyed(-1, () => m.box(-3.1, -0.8, 4.6, 1.2, 1.6, 2.4, '#ffffff'));
    m.box(-3.1, -0.8, 3.4, 1.2, 1.6, 1.2, '#efc394');
  });
  part(4, () => {
    dyed(-1, () => m.box(1.9, -0.8, 4.6, 1.2, 1.6, 2.4, '#ffffff'));
    m.box(1.9, -0.8, 3.4, 1.2, 1.6, 1.2, '#efc394');
  });
  part(0, () => {
    m.box(-1.2, -1.2, 7, 2.4, 2.4, 2.4, '#efc394');
    m.box(-0.75, 1.15, 8.05, 0.45, 0.12, 0.6, '#2a2320');
    m.box(0.3, 1.15, 8.05, 0.45, 0.12, 0.6, '#2a2320');
    dyed(-2, () => m.box(-1.35, -1.35, 8.9, 2.7, 2.7, 0.9, '#ffffff'));
    dyed(-2, () => m.box(-1.35, -1.35, 7.6, 2.7, 0.7, 1.4, '#ffffff'));
  });
  return new Float32Array(m.data);
}

export class Person {
  p: V3;
  yaw = 0;
  shirt: V3;
  hair: V3;
  squash = 0;
  lean = 0;
  limb: [number, number, number, number] = [0, 0, 0, 0];
  private wobble = 1;
  private leap: { from: V3; to: V3; age: number; life: number; high: number } | null = null;
  private walked = 0;
  private pace = 0;
  private cheer = 0;
  private phase: number;

  constructor(public goal: PersonGoal, index: number) {
    this.p = [...goal.spot];
    this.phase = index * 1.7;
    this.shirt = hex(goal.shirt);
    this.hair = hex(goal.hair);
  }

  hop() {
    this.cheer = 1.5;
  }

  get moving() {
    return this.leap !== null || this.pace > 0.02 || this.cheer > 0;
  }

  step(dt: number, time: number, calm: boolean): 'landed' | null {
    const to = this.goal.spot;
    const dx = to[0] - this.p[0], dy = to[1] - this.p[1];
    const far = Math.hypot(dx, dy);
    let event: 'landed' | null = null;
    if (calm) {
      this.p = [...to];
      this.limb = [0, 0, 0, 0];
      return null;
    }
    if (this.goal.frozen && !this.leap) return null;
    if (!this.leap && (far > 46 || Math.abs(to[2] - this.p[2]) > 5)) {
      this.leap = { from: [...this.p], to: [...to], age: -0.13, life: 0.5 + Math.min(far, 260) / 420, high: 14 + far * 0.3 };
    }
    if (this.leap) {
      const l = this.leap;
      l.age += dt;
      this.yaw = turn(this.yaw, Math.atan2(-(l.to[0] - l.from[0]), l.to[1] - l.from[1]), 18, dt);
      if (l.age < 0) {
        this.squash = chase(this.squash, 0.34, 26, dt);
        this.limb = [0, 0, -0.9, -0.9];
      } else {
        const k = clamp(l.age / l.life, 0, 1);
        this.p = l.from.map((v, i) => v + (l.to[i] - v) * k) as V3;
        this.p[2] += Math.sin(k * Math.PI) * l.high;
        this.squash = -0.2 * Math.cos(k * Math.PI) ** 2;
        this.lean = 0.16 * (1 - 2 * k);
        this.limb = [0.9 * (1 - k), -0.9 * (1 - k), 2.6, 2.6];
        if (k >= 1) {
          this.leap = null;
          this.p = [...l.to];
          this.wobble = 0;
          event = 'landed';
        }
      }
      return event;
    }
    this.wobble += dt;
    this.squash = Math.exp(-this.wobble * 8) * Math.cos(this.wobble * 24) * 0.36;
    this.lean = chase(this.lean, 0, 14, dt);
    const speed = far > 0.6 ? Math.max(24, far * 1.6) : 0;
    this.pace = chase(this.pace, speed ? 1 : 0, 14, dt);
    if (speed) {
      const move = Math.min(far, speed * dt);
      this.p[0] += (dx / far) * move;
      this.p[1] += (dy / far) * move;
      this.walked += move;
      this.yaw = turn(this.yaw, Math.atan2(-dx, dy), 14, dt);
    } else this.yaw = turn(this.yaw, Math.sin(time * 0.35 + this.phase) * 0.45, 5, dt);
    this.p[2] = chase(this.p[2], to[2], 14, dt);
    const g = Math.sin(this.walked * 0.62) * 0.85 * this.pace;
    const idle = Math.sin(time * 1.8 + this.phase) * 0.05;
    let left = -g + idle, right = g - idle;
    if (this.goal.working && !speed) {
      const w = time * 9 + this.phase;
      left = 1.25 + Math.sin(w) * 0.55;
      right = 1.25 + Math.sin(w + 2.4) * 0.55;
      this.squash += Math.sin(w * 0.5) * 0.02;
    }
    if (this.cheer > 0) {
      this.cheer -= dt;
      const j = Math.abs(Math.sin(this.cheer * 6.283));
      this.p[2] = to[2] + j * 6;
      left = right = 2.7 + Math.sin(this.cheer * 30) * 0.25;
    }
    this.limb = [g, -g, left, right];
    return null;
  }
}
