import { describe, expect, it } from 'vitest';
import { clockText, eventAt, isWorking, localTime, spotOf, stepAt, taskAt } from '../src/data/clock';
import { SampleSource } from '../src/data/sample';

const task = (s: SampleSource, id: string) => s.room().tasks.find((t) => t.id === id)!;
const needs = (s: SampleSource) => s.room().needs.map((n) => n.id);

describe('clock', () => {
  it('formats minutes past the hour', () => {
    expect(clockText(32.6)).toBe('14:32');
    expect(clockText(61)).toBe('15:01');
  });

  it('holds a waiting task still', () => {
    const s = new SampleSource();
    expect(localTime(task(s, 'window'), 30)).toBe(30);
    expect(localTime(task(s, 'window'), 32.6)).toBe(31);
    expect(localTime(task(s, 'lamps'), 32.6)).toBe(-1);
  });

  it('reads the past', () => {
    const room = new SampleSource().room();
    expect(eventAt(room, 11)).toBeUndefined();
    expect(eventAt(room, 28.8)?.kind).toBe('refused');
    expect(stepAt(room, 'noor', 20)).toBe('Laying the floor');
    expect(taskAt(room, 'kai', 20)).toBeUndefined();
    expect(spotOf(room, 'kai', 20)).toEqual(room.agents[1].home);
    expect(isWorking(room, 'ren', 20)).toBe(true);
    expect(isWorking(room, 'ren', 32.6)).toBe(false);
  });
});

describe('sample room', () => {
  it('gives out a new snapshot on every change', async () => {
    const s = new SampleSource();
    const before = s.room();
    let calls = 0;
    const stop = s.subscribe(() => calls++);
    await s.send({ do: 'message', agent: 'noor', text: 'Make the counter longer' });
    stop();
    await s.send({ do: 'message', agent: 'noor', text: 'Thanks' });
    expect(calls).toBe(1);
    expect(s.room()).not.toBe(before);
    expect(before.events).toHaveLength(13);
  });

  it('pauses one agent without stopping the rest', async () => {
    const s = new SampleSource();
    await s.send({ do: 'pause', agent: 'noor', paused: true });
    const at = localTime(task(s, 'building'), s.now());
    await s.send({ do: 'decide', need: 'stuck', choice: 'misty' });
    s.advance(3);
    expect(s.now()).toBeGreaterThan(33);
    expect(localTime(task(s, 'building'), s.now())).toBeCloseTo(at);
    await s.send({ do: 'pause', agent: 'noor', paused: false });
    s.advance(10);
    expect(needs(s)).toContain('building');
  });

  it('stops time when everyone is paused', async () => {
    const s = new SampleSource();
    await s.send({ do: 'pauseAll', paused: true });
    const at = s.now();
    s.advance(5);
    expect(s.now()).toBe(at);
  });

  it('releases the claim when work is accepted and keeps it when sent back', async () => {
    const s = new SampleSource();
    await s.send({ do: 'decide', need: 'coins', choice: 'back', reason: 'Two more by the dock' });
    expect(task(s, 'coins').state).toBe('doing');
    expect(s.room().claims[0].to).toBeNull();
    s.advance(2.1);
    expect(needs(s)).toContain('coins');
    await s.send({ do: 'decide', need: 'coins', choice: 'accept' });
    expect(s.room().claims[0].to).toBe(s.now());
    expect(stepAt(s.room(), 'ren', s.now())).toBe('Free');
  });

  it('queues work for a busy agent and starts it when they are free', async () => {
    const s = new SampleSource();
    await s.send({ do: 'assign', task: 'lamps', agent: 'noor' });
    expect(task(s, 'lamps').state).toBe('queued');
    s.advance(5);
    expect(task(s, 'building').state).toBe('review');
    expect(task(s, 'lamps').state).toBe('doing');
    s.advance(5);
    expect(needs(s)).toContain('lamps');
  });

  it('moves a task to someone else', async () => {
    const s = new SampleSource();
    await s.send({ do: 'decide', need: 'coins', choice: 'accept' });
    await s.send({ do: 'assign', task: 'building', agent: 'ren' });
    expect(task(s, 'building')).toMatchObject({ agent: 'ren', state: 'doing' });
    expect(stepAt(s.room(), 'noor', s.now())).toBe('Free');
    s.advance(6);
    expect(s.room().needs.find((n) => n.id === 'building')?.agent).toBe('ren');
  });

  it.each(['misty', 'kai'])('finishes the shop when %s goes first', async (first) => {
    const s = new SampleSource();
    await s.send({ do: 'decide', need: 'stuck', choice: first });
    s.advance(12);
    expect(localTime(task(s, 'window'), s.now())).toBeGreaterThan(32.8);
    for (const id of ['server', 'window', 'building']) {
      expect(needs(s)).toContain(id);
      await s.send({ do: 'decide', need: id, choice: 'accept' });
    }
    expect(needs(s)).toContain('together');
    await s.send({ do: 'decide', need: 'together', choice: 'run' });
    expect(task(s, 'together').state).toBe('done');
    expect(s.room().events.at(-1)?.kind).toBe('finale');
  });

  it('runs a task the boss typed in', async () => {
    const s = new SampleSource();
    const card = { make: 'A bench', why: 'Sitting', where: 'Plaza', uses: 'Nothing', looks: 'Wood', done: 'Players can sit', avoid: 'Roads', waits: 'Nothing' };
    await s.send({ do: 'addTask', title: 'Bench', card });
    await s.send({ do: 'decide', need: 'coins', choice: 'accept' });
    const id = s.room().tasks.at(-1)!.id;
    await s.send({ do: 'assign', task: id, agent: 'ren' });
    s.advance(5);
    expect(s.room().needs.find((n) => n.id === id)?.checks).toEqual(['Players can sit']);
  });
});
