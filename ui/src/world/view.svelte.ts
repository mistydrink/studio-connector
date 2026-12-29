import { isWorking, localTime } from '../data/clock';
import { areasAt, centerOf, needSpot, spotOf } from '../data/places';
import type { RoomEvent } from '../data/types';
import { buildTown, type Scene } from '../data/town';
import type { Session } from '../session.svelte';
import type { MapView } from '../view';
import { hex, type V3 } from './math';
import { PINK, World, type Cam, type Frame } from './world';

const HOME: Cam = { x: 212, y: 166, z: -30, yaw: 1.8, pitch: 0.58, dist: 580, shiftX: 0, shiftY: -0.05 };
const WIDE: Cam = { x: 214, y: 140, z: -10, yaw: 1.8, pitch: 0.6, dist: 440, shiftX: 0, shiftY: 0 };
const GOLD = hex('#ffc62e');
const WHITE: V3 = [0.9, 0.92, 1];

let town: Scene | null = null;

export class TownView implements MapView {
  readonly scene = (town ??= buildTown());
  world: World | null = null;
  moved = false;
  broken = $state(false);
  shown = $state(false);
  private timers: ReturnType<typeof setTimeout>[] = [];

  constructor(readonly session: Session) {}

  open(canvas: HTMLCanvasElement) {
    const { session } = this;
    this.world = new World(canvas, this.scene, this.frame, this.cam(), session.calm);
    this.world.onPick = (id) => session.pick(id);
    this.world.onGrab = () => (this.moved = true);
    this.broken = !this.world.ok;
    const quick = session.calm || this.broken;
    this.timers.push(setTimeout(() => (this.shown = true), quick ? 0 : 1500));
    const refit = () => !this.moved && this.aim();
    addEventListener('resize', refit);
    const beat = this.broken ? setInterval(() => session.advance(0.1), 100) : undefined;
    const close = session.show(this, quick ? 0 : 1500);
    return () => {
      clearInterval(beat);
      removeEventListener('resize', refit);
      close();
    };
  }

  destroy() {
    this.timers.forEach(clearTimeout);
    this.world?.destroy();
  }

  aim(life?: number) {
    this.world?.fly(this.cam(), life ?? (this.session.screen === 'boss' ? 1.15 : 0.95));
    this.moved = false;
  }

  private cam(): Cam {
    const { session } = this;
    const small = innerWidth <= 860;
    if (session.screen === 'boss') return this.bossCam();
    const shiftX = small ? 0 : 344 / innerWidth;
    const shiftY = small ? -190 / innerHeight : -0.05;
    if (!session.picked) return { ...HOME, dist: small ? 610 : HOME.dist * Math.max(1, 1.3 / ((innerWidth - 344) / innerHeight)), shiftX, shiftY };
    const [x, y, z] = spotOf(session.room, session.picked, session.at);
    return { x: x + (HOME.x - x) * 0.35, y: y + (HOME.y - y) * 0.45, z: z - 14, yaw: HOME.yaw + (x - 210) * 0.0014, pitch: 0.54, dist: 350, shiftX, shiftY: small ? shiftY : -0.02 };
  }

  private bossCam(): Cam {
    const { need } = this.session;
    if (!need) return WIDE;
    if (need.kind === 'test') return { ...WIDE, dist: 400 };
    const [x, y, z] = needSpot(need);
    if (y > 270) return { x: x + 6, y: 240, z: -4, yaw: 1.7, pitch: 0.42, dist: 250, shiftX: 0, shiftY: 0 };
    return { x: x + 4, y, z: z + 2, yaw: 1.8, pitch: 0.62, dist: need.kind === 'rule' ? 250 : 235, shiftX: 0, shiftY: 0 };
  }

  private frame = (dt: number): Frame => {
    const { session } = this;
    session.advance(dt);
    const { room, at, live } = session;
    const tasks = new Map(room.tasks.map((t) => [t.id, t]));
    const paused = new Set(room.agents.filter((a) => a.paused).map((a) => a.id));
    return {
      clocks: this.scene.tracks.map((id) => (tasks.has(id) ? localTime(tasks.get(id)!, at) : -1)),
      lights: areasAt(room, at).map((a) => ({ id: a.id, box: a.box, from: [a.from[0], a.from[1]], on: a.on, frozen: live && paused.has(tasks.get(a.task)?.agent ?? '') })),
      people: room.agents.map((a) => ({ id: a.id, spot: spotOf(room, a.id, at), working: isWorking(room, a.id, at), frozen: live && a.paused, shirt: a.color, hair: a.hair })),
      frozen: live && session.allPaused,
    };
  };

  react(e: RoomEvent) {
    const w = this.world;
    if (!w?.ok) return;
    const { room, at } = this.session;
    const spot = centerOf(e.task);
    if (e.kind === 'note') w.ring(spotOf(room, e.who, at), WHITE, 26, 1.2, 0.6);
    if (e.kind === 'refused') w.shake();
    if (e.kind === 'contract') w.charge();
    if (e.kind === 'message' && e.to) w.tell(e.to, [innerWidth * 0.8, innerHeight * 0.3]);
    if (e.kind === 'handed') {
      w.ring(spot, undefined, 110, 3, 1);
      w.hop(e.who);
    }
    if (e.kind === 'accepted') {
      w.ring(spot, PINK, 260, 8, 1.5);
      w.burst([spot[0], spot[1], 14], GOLD, 90, 42);
      w.burst([spot[0], spot[1], 10], PINK, 40, 30);
      for (const a of room.agents) w.hop(a.id);
    }
    if (e.kind === 'finale') {
      w.ring([240, 120, 0], PINK, 420, 13, 2.4);
      for (const a of room.agents) w.hop(a.id);
      [[210, 129], [290, 72], [110, 128], [330, 128], [210, 215]].forEach(([x, y], i) =>
        this.timers.push(setTimeout(() => w.burst([x, y, 16], i % 2 ? PINK : GOLD, 90, 46), i * 220)),
      );
    }
  }
}
