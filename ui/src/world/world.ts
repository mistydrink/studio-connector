import type { Scene } from '../data/town';
import { clamp, chase, cross, hex, lookAt, minus, mul, ortho, unit, type V3 } from './math';
import { STRIDE } from './mesh';
import { Person, personMesh, type PersonGoal } from './people';
import { AREAS, DEPTH_FS, LIT_FS, PERSON_VS, RINGS, SPARK_FS, SPARK_VS, TOWN_VS, TRACKS } from './shaders';
import { SPARK_STRIDE, Sparks } from './sparks';

export interface Cam {
  x: number;
  y: number;
  z: number;
  yaw: number;
  pitch: number;
  dist: number;
  shiftX: number;
  shiftY: number;
}

export interface Light {
  id: string;
  box: [number, number, number, number];
  from: [number, number];
  on: boolean;
  frozen: boolean;
}

export interface Frame {
  clocks: number[];
  lights: Light[];
  people: PersonGoal[];
  frozen: boolean;
}

interface Ring {
  x: number;
  y: number;
  age: number;
  life: number;
  reach: number;
  lift: number;
  color: V3;
}

interface Glow {
  id: string;
  light: Light;
  r: number;
  max: number;
  full: boolean;
}

export const PINK = hex('#ff8cc2');
const WHITE: V3 = [0.9, 0.92, 1];
const BG: V3 = [0.0055, 0.006, 0.0072];
const FOV = 0.62;
const LAND = 0.85 * 0.42;

const ease = (k: number) => (k < 0.5 ? 8 * k ** 4 : 1 - (-2 * k + 2) ** 4 / 2);

export class World {
  cam: Cam;
  intro = 0;
  onFrame = new Set<() => void>();
  onPick: (id: string) => void = () => {};
  onGrab: () => void = () => {};
  readonly ok: boolean;
  private gl!: WebGL2RenderingContext;
  private town!: Program;
  private townDepth!: Program;
  private person!: Program;
  private personDepth!: Program;
  private spark!: Program;
  private vao!: WebGLVertexArrayObject;
  private personVao!: WebGLVertexArrayObject;
  private sparkVao!: WebGLVertexArrayObject;
  private sparkBuffer!: WebGLBuffer;
  private maps: { tex: WebGLTexture; fbo: WebGLFramebuffer }[] = [];
  private mapSize = 2048;
  private readonly L = unit([-0.52, 0.46, 0.72]);
  private readonly S: Float32Array;
  private readonly U: Float32Array;
  private M = new Float32Array(16);
  private W = 1;
  private H = 1;
  private personData = personMesh();
  private people = new Map<string, Person>();
  private sparks = new Sparks();
  private rings: Ring[] = [];
  private glows: Glow[] = [];
  private clocks: number[] = [];
  private raf = 0;
  private last = 0;
  private time = 0;
  private tempo = 1;
  private cold = 0;
  private shakeAge = 9;
  private surge = 0;
  private flight: { from: Cam; to: Cam; age: number; life: number; bump: number } | null = null;
  private spin = 0;
  private tilt = 0;
  private mouse = { x: 0, y: 0, px: 0, py: 0, force: 0, inside: false };
  private sway = { x: 0, y: 0 };
  private slow = 0;
  private ratio = Math.min(2, window.devicePixelRatio || 1);
  private dead = false;

  constructor(private canvas: HTMLCanvasElement, private scene: Scene, private feed: (dt: number) => Frame, cam: Cam, public calm: boolean) {
    this.cam = { ...cam };
    const c: V3 = [210, 140, 0];
    this.S = mul(ortho(262, 215, 10, 900), lookAt(c.map((x, i) => x + this.L[i] * 450) as V3, c, [0, 0, 1]));
    this.U = mul(ortho(222, 152, 10, 500), lookAt([210, 142, 300], [210, 142, 0], [0, 1, 0]));
    if (calm) this.intro = 9;
    const gl = canvas.getContext('webgl2', { antialias: true, powerPreference: 'high-performance' });
    this.ok = !!gl;
    if (!gl) return;
    this.gl = gl;
    this.setup();
    canvas.addEventListener('webglcontextlost', this.lost);
    canvas.addEventListener('webglcontextrestored', this.restored);
    canvas.addEventListener('pointerdown', this.down);
    canvas.addEventListener('pointermove', this.move);
    canvas.addEventListener('pointerup', this.up);
    canvas.addEventListener('pointercancel', this.up);
    canvas.addEventListener('pointerleave', this.leave);
    canvas.addEventListener('wheel', this.wheel, { passive: false });
    canvas.addEventListener('keydown', this.key);
    this.raf = requestAnimationFrame(this.loop);
  }

  destroy() {
    this.dead = true;
    cancelAnimationFrame(this.raf);
    this.gl?.getExtension('WEBGL_lose_context')?.loseContext();
  }

  fly(to: Cam, life = 1.05) {
    this.spin = this.tilt = 0;
    if (this.calm) {
      this.cam = { ...to };
      return;
    }
    const from = { ...this.cam };
    const turns = Math.round((from.yaw - to.yaw) / (2 * Math.PI)) * 2 * Math.PI;
    const travel = Math.hypot(to.x - from.x, to.y - from.y);
    this.flight = { from, to: { ...to, yaw: to.yaw + turns }, age: 0, life, bump: Math.min(110, travel * 0.55) };
  }

  ring(at: V3, color: V3 = WHITE, reach = 90, lift = 3, life = 1) {
    if (this.calm) return;
    if (this.rings.length >= RINGS) this.rings.shift();
    this.rings.push({ x: at[0], y: at[1], age: 0, life, reach, lift, color });
  }

  burst(at: V3, color: V3, n = 60, power = 34) {
    if (!this.calm) this.sparks.burst(at, color, n, power);
  }

  shake() {
    this.shakeAge = 0;
  }

  charge() {
    this.surge = 1;
  }

  hop(id: string) {
    this.people.get(id)?.hop();
  }

  tell(id: string, from: [number, number]) {
    if (this.calm) return;
    const person = this.people.get(id);
    if (!person) return;
    const head = (): V3 => [person.p[0], person.p[1], person.p[2] + 12];
    const start = this.ray(from[0], from[1]);
    const eye = this.eye();
    const depth = this.cam.dist * 0.55;
    this.sparks.fling([eye[0] + start[0] * depth, eye[1] + start[1] * depth, eye[2] + start[2] * depth], head, [1, 0.95, 0.85], () => {
      person.hop();
      this.ring([person.p[0], person.p[1], 0], WHITE, 26, 1, 0.6);
    });
  }

  headOf(id: string): V3 {
    const p = this.people.get(id)?.p;
    return p ? [p[0], p[1], p[2] + 15] : [210, 129, 0];
  }

  project(p: V3): [number, number, number] {
    const m = this.M;
    const w = m[3] * p[0] + m[7] * p[1] + m[11] * p[2] + m[15];
    return [
      ((1 + (m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12]) / w) * this.W) / 2,
      ((1 - (m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13]) / w) * this.H) / 2,
      w,
    ];
  }

  private lost = (e: Event) => {
    e.preventDefault();
    cancelAnimationFrame(this.raf);
  };

  private restored = () => {
    this.maps = [];
    this.setup();
    this.raf = requestAnimationFrame(this.loop);
  };

  private setup() {
    const gl = this.gl;
    this.town = new Program(gl, TOWN_VS, LIT_FS);
    this.townDepth = new Program(gl, TOWN_VS, DEPTH_FS);
    this.person = new Program(gl, PERSON_VS, LIT_FS);
    this.personDepth = new Program(gl, PERSON_VS, DEPTH_FS);
    this.spark = new Program(gl, SPARK_VS, SPARK_FS);
    const upload = (data: Float32Array) => {
      const vao = gl.createVertexArray()!;
      gl.bindVertexArray(vao);
      gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
      gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW);
      let offset = 0;
      [3, 3, 3, 4, 3].forEach((size, i) => {
        gl.enableVertexAttribArray(i);
        gl.vertexAttribPointer(i, size, gl.FLOAT, false, STRIDE * 4, offset * 4);
        offset += size;
      });
      return vao;
    };
    this.vao = upload(this.scene.mesh);
    this.personVao = upload(this.personData);
    this.sparkVao = gl.createVertexArray()!;
    this.sparkBuffer = gl.createBuffer()!;
    gl.bindVertexArray(this.sparkVao);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.sparkBuffer);
    gl.bufferData(gl.ARRAY_BUFFER, this.sparks.out.byteLength, gl.DYNAMIC_DRAW);
    [[0, 4, 0], [1, 4, 4], [2, 1, 8]].forEach(([i, size, off]) => {
      gl.enableVertexAttribArray(i);
      gl.vertexAttribPointer(i, size, gl.FLOAT, false, SPARK_STRIDE * 4, off * 4);
    });
    gl.bindVertexArray(null);
    this.makeMaps();
  }

  private makeMaps() {
    const gl = this.gl;
    for (const m of this.maps) {
      gl.deleteTexture(m.tex);
      gl.deleteFramebuffer(m.fbo);
    }
    this.maps = [0, 1].map(() => {
      const tex = gl.createTexture()!, fbo = gl.createFramebuffer()!, n = this.mapSize;
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.DEPTH_COMPONENT24, n, n, 0, gl.DEPTH_COMPONENT, gl.UNSIGNED_INT, null);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_COMPARE_MODE, gl.COMPARE_REF_TO_TEXTURE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_COMPARE_FUNC, gl.LEQUAL);
      gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, tex, 0);
      gl.drawBuffers([gl.NONE]);
      return { tex, fbo };
    });
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
  }

  private get quiet() {
    return !document.hasFocus() && !this.flight && !this.rings.length && !this.sparks.busy && this.intro > 4;
  }

  private loop = (now: number) => {
    if (this.dead) return;
    this.raf = requestAnimationFrame(this.loop);
    const gap = now - this.last;
    if (this.last && this.quiet && gap < 40) return;
    const dt = this.last ? Math.min(0.1, gap / 1000) : 0.016;
    this.last = now;
    if (document.hasFocus()) this.adapt(gap);
    this.step(dt);
    this.draw();
    for (const f of this.onFrame) f();
  };

  private adapt(gap: number) {
    if (this.intro < 4 || gap > 250) return;
    this.slow = clamp(this.slow + (gap > 24 ? 1 : -0.5), 0, 90);
    if (this.slow < 90) return;
    this.slow = 0;
    if (this.ratio > 1) this.ratio = Math.max(1, this.ratio - 0.5);
    else if (this.mapSize > 1024) {
      this.mapSize = 1024;
      this.makeMaps();
    } else if (this.ratio > 0.75) this.ratio = 0.75;
  }

  private step(dt: number) {
    const frame = this.feed(dt);
    this.tempo = chase(this.tempo, frame.frozen || this.calm ? 0 : 1, frame.frozen ? 5 : 3, dt);
    this.cold = chase(this.cold, frame.frozen ? 1 : 0, 6, dt);
    this.time += dt * this.tempo;
    this.intro = Math.min(9, this.intro + dt);
    this.shakeAge += dt;
    this.surge = chase(this.surge, 0, 1.3, dt);

    const old = this.clocks;
    this.clocks = frame.clocks;
    if (!this.calm && old.length) {
      for (const b of this.scene.births) {
        const at = b.at + LAND, was = old[b.track], is = frame.clocks[b.track];
        if (was < at && is >= at && is - was < 1.5) this.sparks.dust(b.spot, b.size);
      }
    }
    this.stepLights(frame.lights, dt);
    this.stepPeople(frame.people, dt);
    for (const r of this.rings) r.age += dt;
    this.rings = this.rings.filter((r) => r.age < r.life);
    this.stepCam(dt);
    const lamps = this.scene.lamps
      .filter((l) => l.at <= 0 || frame.clocks[l.track] > l.at + 0.6)
      .map((l) => ({ p: l.spot, size: 26, color: [1, 0.78, 0.42] as V3, alpha: 0.42 * this.litAt(l.spot) }))
      .filter((l) => l.alpha > 0.01);
    this.sparks.step(dt, lamps);
  }

  private litAt(p: V3) {
    let on = 0;
    for (const g of this.glows) {
      const b = g.light.box;
      if (p[0] < b[0] || p[1] < b[1] || p[0] > b[2] || p[1] > b[3]) continue;
      const d = Math.hypot(p[0] - g.light.from[0], p[1] - g.light.from[1]);
      on = Math.max(on, clamp((g.r - d) / 12, 0, 1) * (g.light.frozen ? 0.3 : 1));
    }
    return on * (1 - this.cold * 0.7) * clamp((this.intro - 1.4) / 0.5, 0, 1);
  }

  private stepLights(lights: Light[], dt: number) {
    for (const light of lights) {
      let g = this.glows.find((q) => q.id === light.id);
      if (!g) {
        if (!light.on) continue;
        if (this.glows.length >= AREAS) this.glows.splice(this.glows.findIndex((q) => q.r <= 0), 1);
        const [x0, y0, x1, y1] = light.box;
        const max = Math.max(...[[x0, y0], [x1, y0], [x0, y1], [x1, y1]].map(([x, y]) => Math.hypot(x - light.from[0], y - light.from[1]))) + 24;
        g = { id: light.id, light, r: 0, max, full: false };
        this.glows.push(g);
      }
      g.light = { ...light, from: g.light.from };
    }
    for (const g of this.glows) {
      const on = g.light.on && lights.some((l) => l.id === g.id);
      if (this.calm) g.r = on ? g.max : 0;
      else if (this.intro < 1.25) g.r = 0;
      else {
        const speed = g.max > 200 ? 210 : 95;
        g.r = clamp(g.r + (on ? speed : -speed * 1.2) * dt * (on ? 0.35 + g.r / g.max : 1), 0, g.max);
      }
    }
  }

  private stepPeople(goals: PersonGoal[], dt: number) {
    goals.forEach((goal, i) => {
      let p = this.people.get(goal.id);
      if (!p) this.people.set(goal.id, (p = new Person(goal, i)));
      p.goal = goal;
      if (p.step(dt, this.time, this.calm) === 'landed') {
        this.sparks.dust(p.p, 12, 1.3);
        this.ring(p.p, WHITE, 24, 1.4, 0.55);
      }
    });
  }

  private stepCam(dt: number) {
    const c = this.cam;
    if (this.flight) {
      const f = this.flight;
      f.age += dt;
      const k = Math.min(1, f.age / f.life), e = ease(k);
      for (const n of Object.keys(f.to) as (keyof Cam)[]) c[n] = f.from[n] + (f.to[n] - f.from[n]) * e;
      c.dist += Math.sin(e * Math.PI) * f.bump;
      if (k >= 1) this.flight = null;
    } else {
      c.yaw += this.spin * dt;
      c.pitch = clamp(c.pitch + this.tilt * dt, 0.18, 1.35);
      this.spin *= Math.exp(-4.2 * dt);
      this.tilt *= Math.exp(-5.5 * dt);
    }
    const m = this.mouse;
    m.force = chase(m.force, m.inside ? 1 : 0, 5, dt);
    const tx = m.inside && !this.grab ? m.x / this.W - 0.5 : 0;
    const ty = m.inside && !this.grab ? m.y / this.H - 0.5 : 0;
    if (!this.calm) {
      this.sway.x = chase(this.sway.x, tx, 3, dt);
      this.sway.y = chase(this.sway.y, ty, 3, dt);
    }
    const ray = this.ray(m.x, m.y), eye = this.eye();
    if (ray[2] < -0.02) {
      const t = -eye[2] / ray[2];
      m.px = chase(m.px, eye[0] + ray[0] * t, 14, dt);
      m.py = chase(m.py, eye[1] + ray[1] * t, 14, dt);
    }
  }

  private view(): Cam {
    const c = this.cam;
    const opening = this.calm ? 1 : 1 - Math.pow(1 - clamp(this.intro / 2.9, 0, 1), 4);
    const aspect = this.W / this.H;
    return {
      ...c,
      yaw: c.yaw + (1 - opening) * 0.85 - this.sway.x * 0.07 + (this.calm ? 0 : Math.sin(this.time * 0.11) * 0.018),
      pitch: clamp(c.pitch + (1 - opening) * 0.34 + this.sway.y * 0.035, 0.15, 1.4),
      dist: c.dist * (1 + (1 - opening) * 0.55) * Math.max(1, 1.5 / aspect),
    };
  }

  private eye(): V3 {
    const c = this.view();
    return [c.x + Math.cos(c.yaw) * Math.cos(c.pitch) * c.dist, c.y + Math.sin(c.yaw) * Math.cos(c.pitch) * c.dist, c.z + Math.sin(c.pitch) * c.dist];
  }

  private ray(x: number, y: number): V3 {
    const eye = this.eye(), c = this.cam;
    const f = unit(minus([c.x, c.y, c.z], eye));
    const r = unit(cross(f, [0, 0, 1])), u = cross(r, f);
    const h = Math.tan(FOV / 2);
    const nx = -((x / this.W) * 2 - 1 + c.shiftX) * h * (this.W / this.H);
    const ny = (1 - (y / this.H) * 2 + c.shiftY) * h;
    return unit([f[0] + r[0] * nx + u[0] * ny, f[1] + r[1] * nx + u[1] * ny, f[2] + r[2] * nx + u[2] * ny]);
  }

  private draw() {
    const gl = this.gl, canvas = this.canvas;
    this.W = canvas.clientWidth || 1;
    this.H = canvas.clientHeight || 1;
    const w = Math.round(this.W * this.ratio), h = Math.round(this.H * this.ratio);
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
    }
    const f = 1 / Math.tan(FOV / 2), n = 8, r = 2200;
    const proj = new Float32Array([(-f * this.H) / this.W, 0, 0, 0, 0, f, 0, 0, this.cam.shiftX, this.cam.shiftY, -(r + n) / (r - n), -1, 0, 0, (-2 * r * n) / (r - n), 0]);
    const eye = this.eye();
    this.M = mul(proj, lookAt(eye, [this.cam.x, this.cam.y, this.cam.z], [0, 0, 1]));

    const H = new Float32Array(RINGS * 4), HC = new Float32Array(RINGS * 3), HA = new Float32Array(RINGS);
    this.rings.forEach((g, i) => {
      const k = g.age / g.life, out = 1 - (1 - k) ** 2.2;
      H.set([g.x, g.y, out * g.reach, g.lift * (1 - k)], i * 4);
      HC.set(g.color, i * 3);
      HA[i] = (1 - k) ** 1.4;
    });
    const clocks = new Float32Array(TRACKS).fill(-1);
    clocks.set(this.clocks.slice(0, TRACKS));

    gl.enable(gl.DEPTH_TEST);
    gl.disable(gl.BLEND);
    gl.viewport(0, 0, this.mapSize, this.mapSize);
    [this.S, this.U].forEach((m, i) => {
      gl.bindFramebuffer(gl.FRAMEBUFFER, this.maps[i].fbo);
      gl.clear(gl.DEPTH_BUFFER_BIT);
      this.scenePass(this.townDepth, this.personDepth, m, H, clocks, () => {});
    });
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, w, h);
    const back = BG.map((x) => Math.pow(Math.min(1, (x * 1.12) / (1 + x * 0.18)), 1 / 2.2));
    gl.clearColor(back[0], back[1], back[2], 1);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    const R = new Float32Array(AREAS * 4), A = new Float32Array(AREAS * 4);
    this.glows.slice(0, AREAS).forEach((g, i) => {
      R.set(g.light.box, i * 4);
      const edge = g.r >= g.max ? 0 : 1;
      A.set([g.light.from[0], g.light.from[1], g.r, g.light.frozen ? -1 : edge], i * 4);
    });
    const dist = this.view().dist;
    this.maps.forEach((m, i) => {
      gl.activeTexture(gl.TEXTURE0 + i);
      gl.bindTexture(gl.TEXTURE_2D, m.tex);
    });
    this.scenePass(this.town, this.person, this.M, H, clocks, (p) => {
      gl.uniformMatrix4fv(p.at('S'), false, this.S);
      gl.uniformMatrix4fv(p.at('U'), false, this.U);
      gl.uniform1i(p.at('s0'), 0);
      gl.uniform1i(p.at('s1'), 1);
      gl.uniform3fv(p.at('L'), this.L);
      gl.uniform3fv(p.at('E'), eye);
      gl.uniform3fv(p.at('bg'), BG);
      gl.uniform2f(p.at('fog'), Math.max(430, dist - 90), Math.max(900, dist + 380));
      gl.uniform4fv(p.at('R'), R);
      gl.uniform4fv(p.at('A'), A);
      gl.uniform3fv(p.at('HC'), HC);
      gl.uniform1fv(p.at('HA'), HA);
      gl.uniform1f(p.at('surge'), this.surge);
      gl.uniform1f(p.at('frozen'), this.cold);
    });

    if (this.sparks.count) {
      gl.useProgram(this.spark.id);
      gl.bindVertexArray(this.sparkVao);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.sparkBuffer);
      gl.bufferSubData(gl.ARRAY_BUFFER, 0, this.sparks.out, 0, this.sparks.count * SPARK_STRIDE);
      gl.uniformMatrix4fv(this.spark.at('M'), false, this.M);
      gl.uniform1f(this.spark.at('px'), h * f * 0.5);
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
      gl.depthMask(false);
      gl.drawArrays(gl.POINTS, 0, this.sparks.count);
      gl.depthMask(true);
      gl.disable(gl.BLEND);
    }
    gl.bindVertexArray(null);
  }

  private scenePass(town: Program, person: Program, M: Float32Array, H: Float32Array, clocks: Float32Array, more: (p: Program) => void) {
    const gl = this.gl;
    for (const p of [town, person]) {
      gl.useProgram(p.id);
      gl.uniformMatrix4fv(p.at('M'), false, M);
      gl.uniform4fv(p.at('H'), H);
      gl.uniform1f(p.at('I'), this.intro);
      gl.uniform1f(p.at('K'), this.time);
      more(p);
      if (p === town) {
        gl.uniform1fv(p.at('W'), clocks);
        gl.uniform3f(p.at('Q'), this.mouse.px, this.mouse.py, this.calm ? 0 : this.mouse.force);
        gl.uniform4f(p.at('B'), this.calm ? 0 : Math.exp(-this.shakeAge * 5), this.shakeAge, 0, 0);
        gl.bindVertexArray(this.vao);
        gl.drawArrays(gl.TRIANGLES, 0, this.scene.mesh.length / STRIDE);
      } else if (this.intro > 1.3) {
        gl.bindVertexArray(this.personVao);
        for (const q of this.people.values()) {
          gl.uniform4f(p.at('at'), q.p[0], q.p[1], q.p[2], q.yaw);
          gl.uniform4f(p.at('limb'), ...q.limb);
          gl.uniform2f(p.at('body'), q.squash, q.lean);
          gl.uniform3fv(p.at('shirt'), q.shirt);
          gl.uniform3fv(p.at('hair'), q.hair);
          gl.drawArrays(gl.TRIANGLES, 0, this.personData.length / STRIDE);
        }
      }
    }
  }

  private grab: { x: number; y: number; at: number; moved: number } | null = null;

  private down = (e: PointerEvent) => {
    this.canvas.setPointerCapture(e.pointerId);
    this.grab = { x: e.clientX, y: e.clientY, at: performance.now(), moved: 0 };
    this.spin = this.tilt = 0;
  };

  private move = (e: PointerEvent) => {
    const box = this.canvas.getBoundingClientRect();
    this.mouse.x = e.clientX - box.left;
    this.mouse.y = e.clientY - box.top;
    this.mouse.inside = true;
    const g = this.grab;
    if (!g) return;
    const dx = e.clientX - g.x, dy = e.clientY - g.y;
    const now = performance.now(), dt = Math.max(4, now - g.at) / 1000;
    g.moved += Math.abs(dx) + Math.abs(dy);
    if (g.moved < 4) return;
    if (this.flight) this.flight = null;
    this.onGrab();
    this.cam.yaw += dx * 0.005;
    this.cam.pitch = clamp(this.cam.pitch + dy * 0.004, 0.18, 1.35);
    this.spin = this.spin * 0.6 + ((dx * 0.005) / dt) * 0.4;
    this.tilt = this.tilt * 0.6 + ((dy * 0.004) / dt) * 0.4;
    this.grab = { x: e.clientX, y: e.clientY, at: now, moved: g.moved };
  };

  private up = () => {
    const g = this.grab;
    this.grab = null;
    if (!g) return;
    if (performance.now() - g.at > 80 || this.calm) this.spin = this.tilt = 0;
    if (g.moved >= 4) return;
    let best = '', near = 40;
    for (const [id, p] of this.people) {
      const q = this.project([p.p[0], p.p[1], p.p[2] + 7]);
      const d = Math.hypot(q[0] - this.mouse.x, q[1] - this.mouse.y);
      if (d < near) [best, near] = [id, d];
    }
    if (best) this.onPick(best);
    else this.ring([this.mouse.px, this.mouse.py, 0], WHITE, 46, 2.4, 0.8);
  };

  private leave = () => {
    this.mouse.inside = false;
  };

  private wheel = (e: WheelEvent) => {
    e.preventDefault();
    if (this.flight) this.flight = null;
    this.onGrab();
    this.cam.dist = clamp(this.cam.dist * Math.exp(e.deltaY * 0.001), 110, 800);
  };

  private key = (e: KeyboardEvent) => {
    const m = ({ ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, 1], ArrowDown: [0, -1] } as Record<string, [number, number]>)[e.key];
    if (!m) return;
    e.preventDefault();
    this.flight = null;
    this.onGrab();
    if (this.calm) {
      this.cam.yaw += m[0] * 0.08;
      this.cam.pitch = clamp(this.cam.pitch + m[1] * 0.06, 0.18, 1.35);
    } else {
      this.spin = clamp(this.spin + m[0] * 0.5, -2, 2);
      this.tilt = clamp(this.tilt + m[1] * 0.35, -1.4, 1.4);
    }
  };
}

class Program {
  readonly id: WebGLProgram;
  private spots = new Map<string, WebGLUniformLocation | null>();

  constructor(private gl: WebGL2RenderingContext, vs: string, fs: string) {
    this.id = gl.createProgram()!;
    for (const [type, source] of [[gl.VERTEX_SHADER, vs], [gl.FRAGMENT_SHADER, fs]] as const) {
      const s = gl.createShader(type)!;
      gl.shaderSource(s, source);
      gl.compileShader(s);
      gl.attachShader(this.id, s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS) && !gl.isContextLost()) throw new Error(gl.getShaderInfoLog(s) ?? 'shader');
    }
    gl.linkProgram(this.id);
    if (!gl.getProgramParameter(this.id, gl.LINK_STATUS) && !gl.isContextLost()) throw new Error(gl.getProgramInfoLog(this.id) ?? 'link');
  }

  at(name: string) {
    if (!this.spots.has(name)) this.spots.set(name, this.gl.getUniformLocation(this.id, name));
    return this.spots.get(name)!;
  }
}

