import type { Minutes, Part, Room, Task } from './types';

export function localTime(task: Task, at: Minutes): Minutes {
  if (!task.runs.length) return -1;
  if (task.runs[0].from > at) return -1;
  let t = task.base;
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

export function isWorking(room: Room, agent: string, at: Minutes): boolean {
  const task = taskAt(room, agent, at);
  return !!task && task.runs.some((r) => r.from <= at && (r.to === null || at < r.to));
}

export function countAt(room: Room, part: Part, at: Minutes): number {
  const task = part.count && room.tasks.find((t) => t.id === part.count!.task);
  if (!task) return 0;
  const t = localTime(task, at);
  return part.count!.at.filter((x) => x <= t).length;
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
