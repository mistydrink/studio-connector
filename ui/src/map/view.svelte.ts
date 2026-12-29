import { countAt } from '../data/clock';
import type { RoomEvent } from '../data/types';
import type { Session } from '../session.svelte';
import type { MapView } from '../view';
import { MapEngine, type Inset } from './engine';
import { buildGraph, type Graph } from './graph';

const PINK = '#ff8cc2';
const GOLD = '#ffc62e';
const WHITE = '#f1f2f5';

export class MindView implements MapView {
  graph = $state.raw<Graph>(null!);
  engine: MapEngine | null = null;
  moved = false;
  private drawn = '';
  private timers: ReturnType<typeof setTimeout>[] = [];

  constructor(private session: Session) {
    this.graph = buildGraph(session.room, session.at, session.live);
  }

  open(canvas: HTMLCanvasElement) {
    const map = (this.engine = new MapEngine(canvas, this.session.calm));
    map.onFrame = (dt) => this.frame(dt);
    map.onGrab = () => (this.moved = true);
    map.spot = this.session.spot;
    map.focus(this.about(), this.inset(), this.most());
    map.set(this.graph, false);
    const refit = () => this.aim();
    addEventListener('resize', refit);
    const close = this.session.show(this, 900);
    return () => {
      removeEventListener('resize', refit);
      close();
    };
  }

  destroy() {
    this.timers.forEach(clearTimeout);
    this.engine?.destroy();
  }

  aim() {
    this.engine?.focus(this.about(), this.inset(), this.most());
    this.moved = false;
  }

  decided(finale: boolean) {
    if (finale) this.engine?.focus([], { ...this.inset(), top: 150 });
  }

  private inset(): Inset {
    const small = innerWidth <= 860;
    if (this.session.screen === 'boss') return small ? { left: 16, right: 16, top: 160, bottom: 20 } : { left: this.session.need && this.session.need.kind !== 'test' ? 420 : 32, right: 456, top: this.session.need ? 96 : 150, bottom: 40 };
    return small ? { left: 10, right: 10, top: 110, bottom: 300 } : { left: 24, right: 372, top: 92, bottom: 96 };
  }

  private about(): string[] {
    const spot = this.session.spot;
    if (!spot) return [];
    const tight = this.session.screen === 'boss' && innerWidth < 1200;
    const kinds = this.session.screen === 'boss' ? ['agent', 'task'] : ['agent', 'task', 'part'];
    return this.graph.nodes.filter((n) => (n.kind === 'boss' && !tight) || (kinds.includes(n.kind) && spot.includes(n.agent ?? ''))).map((n) => n.id);
  }

  private most() {
    return this.session.screen === 'boss' ? 1.3 : this.session.picked ? 1.15 : 1.05;
  }

  private frame(dt: number) {
    const { session } = this;
    session.advance(dt);
    const graph = buildGraph(session.room, session.at, session.live);
    const key = JSON.stringify(graph);
    if (key !== this.drawn) {
      this.drawn = key;
      this.graph = graph;
    }
    if (this.engine) this.engine.spot = session.spot;
    this.engine?.set(this.graph, session.live && session.allPaused);
  }

  private color(agent: string) {
    return this.session.room.agents.find((a) => a.id === agent)?.color ?? WHITE;
  }

  passed(before: number) {
    for (const part of this.session.room.parts) {
      if (!part.count || countAt(this.session.room, part, this.session.at) <= countAt(this.session.room, part, before)) continue;
      const task = this.session.room.tasks.find((t) => t.id === part.count!.task);
      if (!task?.agent) continue;
      const color = this.color(task.agent);
      this.engine?.send([`agent:${task.agent}`, `task:${task.id}`, `part:${part.id}`], color, 4.5, (id, last) => last && this.engine?.burst(id, color, 5, 170), 1100);
    }
  }

  react(e: RoomEvent) {
    const m = this.engine;
    if (!m) return;
    const me = `agent:${e.who}`, color = this.color(e.who);
    const task = e.task && `task:${e.task}`, part = e.part && `part:${e.part}`;
    const down = [me, task, part].filter((id): id is string => !!id);
    if (e.kind === 'note' && down.length > 1) m.send(down, color, 6.5, (id, last) => last && m.burst(id, color, 10, 220));
    if (e.kind === 'refused' && part) {
      m.send(down, color, 8, (id, last) => {
        if (!last) return;
        m.shake(id);
        m.ring(id, WHITE, 130, 190, 0.6);
        m.burst(id, WHITE, 26, 380);
        m.send([id, me], WHITE, 6, (_, end) => end && m.shake(me), 1000);
      }, 1100);
    }
    if (e.kind === 'contract') {
      const to = e.to && `task:${e.to}`;
      m.send([...down, ...(to ? [to] : [])], color, 8, (id, last) => last && m.ring(id, color, 120, 90, 0.7));
    }
    if (e.kind === 'handed' && task) {
      m.ring(task, color, 170, 130, 0.8);
      m.send([task, me, 'boss'], color, 9, (id, last) => last && (m.ring(id, color, 150, 60, 0.8), m.burst(id, color, 24)));
    }
    if (e.kind === 'message') m.send(['boss', ...(e.to ? [`agent:${e.to}`] : []), ...(task ? [task] : [])], WHITE, 7, (id, last) => last && m.ring(id, WHITE, 90, 40, 0.6));
    if (e.kind === 'accepted' && task) {
      m.send(['boss', `agent:${e.to}`, task], PINK, 11, (id, last) => {
        if (!last) return;
        m.ring(id, PINK, 900, 620, 1.3);
        m.burst(id, GOLD, 70, 620);
        m.burst(id, PINK, 50, 460);
      }, 1300);
    }
    if (e.kind === 'finale') {
      m.ring('boss', PINK, 1300, 900, 1.8);
      this.graph.nodes.filter((n) => n.kind !== 'group').forEach((n, i) => {
        const time = setTimeout(() => {
          m.kick(n.id, 6);
          m.burst(n.id, i % 2 ? GOLD : n.lit ? n.color : PINK, 22, 520);
        }, 120 + n.y * 1.5 + (i % 5) * 45);
        this.timers.push(time);
      });
    }
  }
}
