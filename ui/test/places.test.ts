import { expect, it } from 'vitest';
import { areasAt, spotOf } from '../src/data/places';
import { SampleSource } from '../src/data/sample';

it('lights an area only while its task holds it', () => {
  const room = new SampleSource().room();
  const on = (at: number) => areasAt(room, at).filter((a) => a.on).map((a) => a.task);
  expect(on(11)).toEqual([]);
  expect(on(13)).toEqual(['coins']);
  expect(on(20).sort()).toEqual(['building', 'coins']);
});

it('walks agents along their task and sends newcomers to the middle', () => {
  const room = new SampleSource().room();
  expect(spotOf(room, 'ren', 11)).not.toEqual(spotOf(room, 'ren', 14));
  expect(spotOf(room, 'someone new', 14)).toEqual([210, 129, 0]);
});
