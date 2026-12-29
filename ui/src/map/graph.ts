import { countAt, isWorking, stepAt, taskAt } from '../data/clock';
import type { Minutes, Room, Task } from '../data/types';

export interface Node {
  id: string;
  kind: 'boss' | 'agent' | 'task' | 'part' | 'group';
  x: number;
  y: number;
  w: number;
  h: number;
  title: string;
  note: string;
  color: string;
  lit: boolean;
  done: boolean;
  frozen: boolean;
  agent: string | null;
  need: string | null;
  locked: boolean;
  fill: number;
}

export interface Edge {
  id: string;
  from: string;
  to: string;
  color: string;
  lit: boolean;
  frozen: boolean;
  dashed: boolean;
  thin: boolean;
  side: boolean;
}

export interface Graph {
  nodes: Node[];
  edges: Edge[];
  wide: number;
  tall: number;
}

const PITCH = 222;
const STACK = 104;
const GRAY = '#8b909c';
const CHIP = { w: 152, h: 50, gap: 8, pad: 12, head: 40 };

const upper = (s: string) => (s ? s[0].toUpperCase() + s.slice(1) : s);

function taskNote(room: Room, task: Task, at: Minutes, live: boolean): string {
  if (live) return upper(task.note);
  if (!task.runs.length || task.runs[0].from > at) return 'Not started';
  if (task.doneAt !== null && task.doneAt <= at) return 'Done';
  return task.agent ? stepAt(room, task.agent, at) : upper(task.note);
}

export function buildGraph(room: Room, at: Minutes, live: boolean): Graph {
  const nodes: Node[] = [];
  const edges: Edge[] = [];
  const node = (n: Partial<Node> & Pick<Node, 'id' | 'kind' | 'x' | 'y' | 'w' | 'h' | 'title'>) =>
    nodes.push({ note: '', color: GRAY, lit: false, done: false, frozen: false, agent: null, need: null, locked: false, fill: -1, ...n });
  const edge = (e: Partial<Edge> & Pick<Edge, 'id' | 'from' | 'to'>) =>
    edges.push({ color: GRAY, lit: false, frozen: false, dashed: false, thin: false, side: false, ...e });

  const loose = room.tasks.filter((t) => !t.agent);
  const columns = room.agents.length + (loose.length ? 1 : 0);
  const x = (i: number) => (i - (columns - 1) / 2) * PITCH;
  const needs = new Map(live && room.boss === room.me ? room.needs.filter((n) => n.kind === 'review' || n.kind === 'test').map((n) => [n.id, n.id]) : []);
  let deepest = 1;

  node({ id: 'boss', kind: 'boss', x: 0, y: 0, w: 178, h: 72, title: room.boss, note: 'Boss', agent: room.boss, lit: true });

  const addTask = (task: Task, column: number, row: number, from: string) => {
    const agent = room.agents.find((a) => a.id === task.agent);
    const begun = task.runs.length > 0 && task.runs[0].from <= at;
    const done = task.doneAt !== null && task.doneAt <= at;
    const lit = begun && !done;
    const frozen = live && !!agent?.paused;
    const color = agent?.color ?? GRAY;
    deepest = Math.max(deepest, row + 1);
    node({
      id: `task:${task.id}`, kind: 'task', x: x(column), y: 306 + row * STACK, w: 200, h: 66, title: task.title, note: taskNote(room, task, at, live),
      color, lit, done, frozen, agent: task.agent, need: needs.get(task.id) ?? null,
    });
    edge({ id: `task:${task.id}`, from, to: `task:${task.id}`, color, lit, frozen, dashed: !begun && !done, side: row > 0 });
  };

  room.agents.forEach((agent, i) => {
    const frozen = live && agent.paused;
    const lit = isWorking(room, agent.id, at);
    node({
      id: `agent:${agent.id}`, kind: 'agent', x: x(i), y: 150, w: 200, h: 72, title: agent.id, note: frozen ? 'Paused' : stepAt(room, agent.id, at),
      color: agent.color, lit, frozen, agent: agent.id,
    });
    edge({ id: `agent:${agent.id}`, from: 'boss', to: `agent:${agent.id}`, color: agent.color, lit: lit || !!taskAt(room, agent.id, at), frozen });
    room.tasks.filter((t) => t.agent === agent.id).forEach((t, row) => addTask(t, i, row, `agent:${agent.id}`));
  });
  loose.forEach((t, row) => addTask(t, columns - 1, row, 'boss'));

  const groups = room.groups.map((name) => {
    const parts = room.parts.filter((p) => p.group === name);
    const across = parts.length > 2 ? 2 : 1;
    return { name, parts, across, down: Math.ceil(parts.length / across), w: CHIP.pad * 2 + across * CHIP.w + (across - 1) * CHIP.gap };
  });
  const GAP = 26;
  const total = groups.reduce((s, g) => s + g.w, 0) + GAP * (groups.length - 1);
  const down = Math.max(...groups.map((g) => g.down));
  const top = 306 + (deepest - 1) * STACK + 33 + 66;
  const h = CHIP.head + down * (CHIP.h + CHIP.gap) - CHIP.gap + CHIP.pad;
  let left = -total / 2;
  for (const g of groups) {
    node({ id: `group:${g.name}`, kind: 'group', x: left + g.w / 2, y: top + h / 2, w: g.w, h, title: g.name });
    g.parts.forEach((part, i) => {
      const touches = room.touches.filter((t) => t.part === part.id && !t.uses && t.from <= at);
      const open = touches.find((t) => t.to === null || t.to > at);
      const owner = open && room.agents.find((a) => a.id === room.tasks.find((t) => t.id === open.task)?.agent);
      const n = countAt(room, part, at);
      node({
        id: `part:${part.id}`, kind: 'part', w: CHIP.w, h: CHIP.h, title: part.name, locked: !!part.locked,
        x: left + CHIP.pad + CHIP.w / 2 + (i % g.across) * (CHIP.w + CHIP.gap), y: top + CHIP.head + CHIP.h / 2 + Math.floor(i / g.across) * (CHIP.h + CHIP.gap),
        color: owner?.color ?? GRAY, lit: !!owner, frozen: live && !!owner?.paused, agent: owner?.id ?? null, done: !open && touches.length > 0,
        note: n && part.count ? `${n * part.count.each} ${n * part.count.each === 1 ? part.count.one : part.count.many}` : '',
        fill: part.count && (owner || n) ? n / part.count.at.length : -1,
      });
    });
    left += g.w + GAP;
  }
  for (const t of room.touches) {
    if (t.from > at || (t.to !== null && t.to <= at)) continue;
    const agent = room.agents.find((a) => a.id === room.tasks.find((q) => q.id === t.task)?.agent);
    edge({ id: `${t.task}>${t.part}`, from: `task:${t.task}`, to: `part:${t.part}`, color: agent?.color ?? GRAY, lit: true, frozen: live && !!agent?.paused, dashed: !!t.uses, thin: true });
  }
  return { nodes, edges, wide: Math.max(total, columns * PITCH), tall: top + h + 40 };
}
