import { expect, it } from 'vitest';
import { buildTown } from '../src/data/town';
import { STRIDE } from '../src/world/mesh';

it('builds a clean mesh with every timed part on a known track', () => {
  const town = buildTown();
  expect(town.mesh.length % (STRIDE * 3)).toBe(0);
  expect(town.mesh.every(Number.isFinite)).toBe(true);
  expect(town.births.length).toBeGreaterThan(60);
  for (const b of town.births) expect(town.tracks[b.track]).toBeTruthy();
});
