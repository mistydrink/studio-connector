import { clockText, eventAt, isWorking, localTime, spotOf } from './data/clock';
import type { Command, Need, Room, RoomEvent, RoomSource } from './data/types';
import type { Scene } from './data/town';
import { hex, type V3 } from './world/math';
import { PINK, World, type Cam, type Frame, type Light } from './world/world';

export type Screen = 'map' | 'boss';

const REPLAY_SPEED = 2.2;
const HOME: Cam = { x: 212, y: 166, z: -30, yaw: 1.8, pitch: 0.58, dist: 580, shiftX: 0, shiftY: -0.05 };
const WIDE: Cam = { x: 214, y: 140, z: -10, yaw: 1.8, pitch: 0.6, dist: 440, shiftX: 0, shiftY: 0 };
const GOLD = hex('#ffc62e');

export class Session {
  room = $state.raw<Room>(null!);
  at = $state(0);
  now = $state(0);
  live = $state(true);
  playing = $state(false);
  screen = $state<Screen>('map');
  picked = $state<string | null>(null);
  needId = $state<string | null>(null);
  ready = $state(false);
  broken = $state(false);
  failed = $state('');
  readonly calm: boolean;
  world: World | null = null;
  private stop: (() => void)[] = [];
  private wasGrabbed = false;

  need = $derived(this.room.needs.find((n) => n.id === this.needId) ?? this.room.needs[0] ?? null);
  isBoss = $derived(this.room.boss === this.room.me);
  allPaused = $derived(this.room.agents.every((a) => a.paused));
  said = $derived(eventAt(this.room, this.at));
  clock = $derived(clockText(this.at));

  constructor(readonly source: RoomSource, readonly scene: Scene) {
    this.calm = matchMedia('(prefers-reduced-motion: reduce)').matches;
    this.room = source.room();
    this.at = this.now = source.now();
  }

  open(canvas: HTMLCanvasElement) {
    this.stop.push(this.source.subscribe(() => (this.room = this.source.room())));
    this.world = new World(canvas, this.scene, this.frame, HOME, this.calm);
    this.world.onPick = (id) => this.pick(id);
    this.world.onGrab = () => (this.wasGrabbed = true);
    this.broken = !this.world.ok;
    if (this.calm || this.broken) this.begin();
    else {
      const timer = setTimeout(() => this.begin(), 1500);
      this.stop.push(() => clearTimeout(timer));
    }
    return () => {
      for (const s of this.stop) s();
      this.stop = [];
      this.world?.destroy();
    };
  }

  private begin() {
    if (this.ready) return;
    this.ready = true;
    this.stop.push(this.source.start());
    if (this.broken) {
      const timer = setInterval(() => this.move(0.1), 100);
      this.stop.push(() => clearInterval(timer));
    }
  }

  private move(dt: number) {
    const before = this.at;
    const now = (this.now = this.source.now());
    if (this.live) this.at = now;
    else if (this.playing) {
      this.at = Math.min(now, this.at + dt * REPLAY_SPEED);
      if (this.at >= now) this.goLive();
    }
    if (this.at > before && this.at - before < 1.5) {
      for (const e of this.room.events) if (e.at > before && e.at <= this.at) this.react(e);
    }
  }

  private frame = (dt: number): Frame => {
    this.move(dt);
    const { room, at } = this;
    const tasks = new Map(room.tasks.map((t) => [t.id, t]));
    const lights: Light[] = room.claims.map((c) => {
      const task = tasks.get(c.task);
      const paused = room.agents.find((a) => a.id === task?.agent)?.paused ?? false;
      const start = task?.path[0]?.spot ?? [240, 120, 0];
      return { id: c.id, box: c.box, from: [start[0], start[1]], on: at >= c.from && (c.to === null || at < c.to), frozen: this.live && paused };
    });
    return {
      clocks: this.scene.tracks.map((id) => (tasks.has(id) ? localTime(tasks.get(id)!, at) : -1)),
      lights,
      people: room.agents.map((a) => ({
        id: a.id, spot: spotOf(room, a.id, at), working: isWorking(room, a.id, at), frozen: this.live && a.paused, shirt: a.shirt, hair: a.hair,
      })),
      frozen: this.live && this.allPaused,
    };
  };

  private react(e: RoomEvent) {
    const w = this.world;
    if (!w) return;
    const spot = (e.spot ?? null) as V3 | null;
    if (e.kind === 'refused') w.shake();
    if (e.kind === 'contract') w.charge();
    if (e.kind === 'handed' && spot) {
      w.ring(spot, undefined, 110, 3, 1);
      w.hop(e.who);
    }
    if (e.kind === 'accepted' && spot) {
      w.ring(spot, PINK, 260, 8, 1.5);
      w.burst([spot[0], spot[1], 14], GOLD, 90, 42);
      w.burst([spot[0], spot[1], 10], PINK, 40, 30);
      for (const a of this.room.agents) w.hop(a.id);
    }
    if (e.kind === 'finale') {
      w.ring([240, 120, 0], PINK, 420, 13, 2.4);
      for (const a of this.room.agents) w.hop(a.id);
      [[210, 129], [290, 72], [110, 128], [330, 128], [210, 215]].forEach(([x, y], i) =>
        setTimeout(() => w.burst([x, y, 16], i % 2 ? PINK : GOLD, 90, 46), i * 220),
      );
    }
  }

  async send(command: Command) {
    this.failed = '';
    try {
      await this.source.send(command);
      return true;
    } catch {
      this.failed = 'That didn’t go through';
      return false;
    }
  }

  frameFor(need: Need | null): Cam {
    if (!need) return WIDE;
    if (need.kind === 'test') return { ...WIDE, dist: 400 };
    const [x, y, z] = need.spot;
    if (y > 270) return { x: x + 6, y: 240, z: -4, yaw: 1.7, pitch: 0.42, dist: 250, shiftX: 0, shiftY: 0 };
    return { x: x + 4, y, z: z + 2, yaw: 1.8, pitch: 0.62, dist: need.kind === 'rule' ? 250 : 235, shiftX: 0, shiftY: 0 };
  }

  private aim(life?: number) {
    if (!this.world) return;
    if (this.screen === 'boss') this.world.fly(this.frameFor(this.need), life);
    else if (this.picked) {
      const [x, y, z] = spotOf(this.room, this.picked, this.at);
      this.world.fly({ x: x + (HOME.x - x) * 0.35, y: y + (HOME.y - y) * 0.45, z: z - 14, yaw: HOME.yaw + (x - 210) * 0.0014, pitch: 0.54, dist: 350, shiftX: 0.16, shiftY: -0.02 }, life ?? 0.9);
    } else this.world.fly(HOME, life);
    this.wasGrabbed = false;
  }

  go(screen: Screen, need?: string) {
    if (need) this.needId = need;
    if (screen === this.screen && !need) return;
    this.screen = screen;
    if (screen === 'boss') {
      this.picked = null;
      this.goLive();
    }
    this.aim(1.15);
  }

  choose(need: string) {
    this.needId = need;
    this.aim();
  }

  async decide(need: Need, choice: string, reason?: string) {
    if (!(await this.send({ do: 'decide', need: need.id, choice, reason }))) return;
    this.needId = null;
    const finale = need.kind === 'test';
    setTimeout(() => this.screen === 'boss' && this.aim(finale ? 1.6 : 1.15), finale || choice !== 'accept' ? 60 : 620);
  }

  pick(id: string | null) {
    if (this.screen !== 'map') return;
    this.picked = this.picked === id ? null : id;
    if (this.picked || !this.wasGrabbed) this.aim();
  }

  tell(id: string, text: string, from: [number, number]) {
    this.world?.tell(id, from);
    return this.send({ do: 'message', agent: id, text });
  }

  goLive() {
    this.live = true;
    this.playing = false;
    this.at = this.source.now();
  }

  toggle() {
    if (this.playing) this.playing = false;
    else {
      if (this.live || this.at >= this.now - 0.1) this.at = this.room.start + 1.6;
      this.live = false;
      this.playing = true;
    }
  }

  scrub(at: number) {
    const now = this.source.now();
    if (at >= now - 0.08) this.goLive();
    else {
      this.live = false;
      this.playing = false;
      this.at = Math.max(this.room.start, at);
    }
  }

  jump(way: -1 | 1) {
    const now = this.source.now();
    const next = way > 0
      ? this.room.events.find((e) => e.at > this.at + 0.01)?.at ?? now
      : this.room.events.findLast((e) => e.at < this.at - 0.15)?.at ?? this.room.start;
    const before = this.at;
    this.scrub(next + (next >= now ? 0 : 0.02));
    if (way > 0 && this.at > before) {
      const e = this.room.events.find((x) => x.at === next);
      if (e) this.react(e);
    }
  }
}
