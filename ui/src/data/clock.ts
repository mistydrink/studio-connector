import type { Minutes, Room, Spot, Task } from './types';

export function localTime(task: Task, at: Minutes): Minutes {
  if (!task.runs.length) return -1;
  let t = task.runs[0].from > at ? -1 : task.path.length ? task.path[0].at : 0;
  if (t < 0) return t;
  for (const run of task.runs) t += Math.max(0, Math.min(run.to ?? at, at) - run.from);
  return t;
}

export function taskAt(room: Room, agent: string, at: Minutes): Task | undefined {
  let best: Task | undefined;
  let latest = -1;
  for (const task of room.tasks) {
    if (task.agent !== agent || (task.doneAt !== null && at >= task.doneAt)) continue;
    for (const run of task.runs) {
      if (run.from <= at && run.from > latest) {
        latest = run.from;
        best = task;
      }
    }
  }
  return best;
}

export function spotOf(room: Room, agent: string, at: Minutes): Spot {
  const home = room.agents.find((a) => a.id === agent)?.home ?? [0, 0, 0];
  const task = taskAt(room, agent, at);
  if (!task) return home;
  const t = localTime(task, at);
  let spot = home;
  for (const p of task.path) if (p.at <= t) spot = p.spot;
  return spot;
}

export function isWorking(room: Room, agent: string, at: Minutes): boolean {
  const task = taskAt(room, agent, at);
  return !!task && task.runs.some((r) => r.from <= at && (r.to === null || at < r.to));
}

export function stepAt(room: Room, agent: string, at: Minutes): string {
  let text = '';
  for (const s of room.steps) if (s.agent === agent && s.at <= at) text = s.text;
  return text;
}

export function eventAt(room: Room, at: Minutes) {
  let last;
  for (const e of room.events) if (e.at <= at) last = e;
  return last;
}

export function clockText(at: Minutes): string {
  const m = Math.floor(at + 1e-6);
  return `${String(14 + Math.floor(m / 60)).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}`;
}
