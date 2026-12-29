import { expect, it } from 'vitest';
import { SampleSource } from '../src/data/sample';
import { buildGraph } from '../src/map/graph';

const at = (s: SampleSource, t = s.now(), live = true) => buildGraph(s.room(), t, live);

it('hangs every agent under the boss and every task under its agent', () => {
  const g = at(new SampleSource());
  const from = (id: string) => g.edges.find((e) => e.to === id)?.from;
  expect(from('agent:kai')).toBe('boss');
  expect(from('task:building')).toBe('agent:noor');
  expect(from('task:lamps')).toBe('boss');
  const ids = new Set(g.nodes.map((n) => n.id));
  for (const e of g.edges) expect(ids.has(e.from) && ids.has(e.to)).toBe(true);
});

it('keeps nodes of the same kind from overlapping', () => {
  const g = at(new SampleSource());
  const solid = g.nodes.filter((n) => n.kind !== 'group');
  for (const a of solid) for (const b of solid) {
    if (a === b) continue;
    expect(Math.abs(a.x - b.x) >= (a.w + b.w) / 2 || Math.abs(a.y - b.y) >= (a.h + b.h) / 2, `${a.id} ${b.id}`).toBe(true);
  }
});

it('sorts each part of the game into its group', () => {
  const s = new SampleSource();
  const g = at(s);
  for (const part of s.room().parts) {
    const box = g.nodes.find((n) => n.id === `group:${part.group}`)!, chip = g.nodes.find((n) => n.id === `part:${part.id}`)!;
    expect(Math.abs(box.x - chip.x)).toBeLessThanOrEqual((box.w - chip.w) / 2);
    expect(Math.abs(box.y - chip.y)).toBeLessThanOrEqual((box.h - chip.h) / 2);
  }
});

it('lights only what is being worked on, now and in replay', async () => {
  const s = new SampleSource();
  const lit = (g: ReturnType<typeof at>) => g.nodes.filter((n) => n.kind === 'part' && n.lit).map((n) => n.title);
  expect(lit(at(s, 13, false))).toEqual(['ShopServer', 'Plaza coins']);
  await s.send({ do: 'decide', need: 'coins', choice: 'accept' });
  expect(lit(at(s))).not.toContain('Plaza coins');
});

it('moves the branch when a task changes hands', async () => {
  const s = new SampleSource();
  await s.send({ do: 'assign', task: 'lamps', agent: 'ren' });
  expect(at(s).edges.find((e) => e.to === 'task:lamps')?.from).toBe('agent:ren');
});
