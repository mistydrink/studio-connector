import { clockText } from './data/clock';
import type { Command, Need, Room, RoomEvent, RoomSource } from './data/types';
import { saveMap, savedMap, type MapKind, type MapView } from './view';

export type Screen = 'map' | 'boss';

const REPLAY_SPEED = 2.2;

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
  failed = $state('');
  readonly calm: boolean;
  map = $state<MapKind>(savedMap());
  view: MapView | null = null;
  private heard = 0;
  private stopFeed: (() => void) | null = null;
  private stopSource: (() => void) | null = null;

  need = $derived(this.room.needs.find((n) => n.id === this.needId) ?? this.room.needs[0] ?? null);
  isBoss = $derived(this.room.boss === this.room.me);
  allPaused = $derived(this.room.agents.every((a) => a.paused));
  spot = $derived.by((): string[] | null => {
    if (this.screen === 'map') return this.picked ? [this.picked] : null;
    const list = (this.need?.about ?? []).map((id) => {
      const [kind, name] = id.split(':');
      return kind === 'agent' ? name : this.room.tasks.find((t) => t.id === name)?.agent;
    }).filter((a) => !!a) as string[];
    return list.length ? [...new Set(list)] : null;
  });
  clock = $derived(clockText(this.at));

  constructor(readonly source: RoomSource) {
    this.calm = matchMedia('(prefers-reduced-motion: reduce)').matches;
    this.room = source.room();
    this.at = this.now = source.now();
    this.heard = this.room.events.length;
  }

  show(view: MapView, wait: number) {
    this.view = view;
    this.stopFeed ??= this.source.subscribe(() => (this.room = this.source.room()));
    const timer = setTimeout(() => this.begin(), this.ready || this.calm ? 0 : wait);
    return () => {
      clearTimeout(timer);
      if (this.view === view) this.view = null;
      view.destroy();
    };
  }

  private begin() {
    this.ready = true;
    this.stopSource ??= this.source.start();
  }

  close() {
    this.stopFeed?.();
    this.stopSource?.();
    this.stopFeed = this.stopSource = null;
  }

  useMap(kind: MapKind) {
    this.map = kind;
    saveMap(kind);
  }

  advance(dt: number) {
    const before = this.at;
    const now = (this.now = this.source.now());
    if (this.live) this.at = now;
    else if (this.playing) {
      this.at = Math.min(now, this.at + dt * REPLAY_SPEED);
      if (this.at >= now) this.goLive();
    }
    const { events } = this.room;
    const fresh = this.live ? events.slice(this.heard) : events.filter((e) => e.at > before && e.at <= this.at);
    this.heard = events.length;
    for (const e of fresh) this.view?.react(e);
    if (this.at > before && this.at - before < 1.5) this.view?.passed?.(before);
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

  go(screen: Screen, need?: string) {
    if (need) this.needId = need;
    if (screen === this.screen && !need) return;
    this.screen = screen;
    if (screen === 'boss') {
      this.picked = null;
      this.goLive();
    }
    this.view?.aim();
  }

  choose(need: string) {
    this.needId = need;
    this.view?.aim();
  }

  async decide(need: Need, choice: string, reason?: string) {
    this.view?.decided?.(need.kind === 'test');
    if (!(await this.send({ do: 'decide', need: need.id, choice, reason }))) return;
    this.needId = null;
    if (need.kind !== 'test') setTimeout(() => this.screen === 'boss' && this.view?.aim(), choice === 'accept' ? 1150 : 500);
  }

  pick(id: string | null) {
    if (this.screen !== 'map') return;
    this.picked = this.picked === id ? null : id;
    if (this.picked || !this.view?.moved) this.view?.aim();
  }

  reset() {
    this.picked = null;
    this.view?.aim();
  }

  goLive() {
    this.live = true;
    this.playing = false;
    this.at = this.source.now();
  }

  toggle() {
    if (this.playing) this.playing = false;
    else {
      if (this.live || this.at >= this.now - 0.1) this.at = this.room.start + 1.4;
      this.live = false;
      this.playing = true;
    }
  }

  scrub(at: number) {
    if (at >= this.source.now() - 0.04) this.goLive();
    else {
      this.live = false;
      this.playing = false;
      this.at = Math.max(this.room.start, at);
    }
  }

  revisit(e: RoomEvent) {
    this.scrub(e.at + 0.01);
    this.view?.react(e);
  }

  jump(way: -1 | 1) {
    const list = this.room.events;
    const next = way > 0 ? list.find((e) => e.at > this.at + 0.011) : list.findLast((e) => e.at < this.at - 0.02);
    if (next) this.revisit(next);
    else if (way > 0) this.goLive();
    else this.scrub(this.room.start);
  }
}
