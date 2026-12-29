import { localTime, taskAt } from './clock';
import type { Minutes, Need, Room } from './types';

export type Spot = [x: number, y: number, z: number];
export type Box = [x0: number, y0: number, x1: number, y1: number];

export interface ShopItem {
  name: string;
  price: number;
  at: Minutes;
}

const MIDDLE: Spot = [210, 129, 0];

const HOMES: Record<string, Spot> = {
  misty: [196, 176, 0.4], kai: [208, 60, 0.4], noor: [236, 128, 0.4], ren: [206, 172, 0.4],
};

const PATHS: Record<string, { at: Minutes; spot: Spot }[]> = {
  server: [{ at: 12, spot: [77, 282.4, -9] }],
  window: [{ at: 24, spot: [213, 40, 0.4] }],
  building: [
    { at: 16, spot: [292, 104, 0.2] }, { at: 17.8, spot: [272, 78, 2.2] }, { at: 20.6, spot: [312, 74, 2.2] },
    { at: 24.6, spot: [272, 66, 2.2] }, { at: 26.6, spot: [300, 64, 2.2] }, { at: 28.6, spot: [314, 70, 2.2] },
    { at: 30.4, spot: [264, 72, 2.2] }, { at: 31.4, spot: [312, 86, 2.2] }, { at: 33.6, spot: [272, 98, 0.2] },
    { at: 35, spot: [308, 104, 0.2] }, { at: 36.2, spot: [290, 108, 0.2] },
  ],
  coins: [
    { at: 12.4, spot: [210, 168, 1.3] }, { at: 13.8, spot: [184, 113, 1.3] }, { at: 14.6, spot: [232, 114, 1.3] },
    { at: 16, spot: [186, 133, 1.3] }, { at: 16.6, spot: [235, 134, 1.3] }, { at: 17.4, spot: [186, 146, 1.3] },
    { at: 18.2, spot: [208, 150, 1.3] }, { at: 19.4, spot: [234, 144, 1.3] }, { at: 20.6, spot: [216, 152, 1.3] },
    { at: 28.8, spot: [176, 152, 1.3] }, { at: 30.2, spot: [232, 156, 1.3] }, { at: 32.2, spot: [216, 152, 1.3] },
  ],
  lamps: [{ at: 0, spot: [210, 222, 0.4] }, { at: 0.9, spot: [207, 236, 0.3] }, { at: 2, spot: [213, 254, 0.3] }, { at: 3.1, spot: [207, 270, 0.3] }],
};

const BOXES: Record<string, Box> = {
  Plaza: [166, 96, 254, 162], ShopBuilding: [248, 38, 332, 106], Dock: [196, 222, 224, 284],
};
const WHOLE: Box = [-20, -20, 440, 300];

const CENTERS: Record<string, Spot> = {
  server: [77, 282, -9], window: [213, 40, 10], building: [290, 72, 2], coins: MIDDLE, lamps: [210, 250, 0],
};

export const SHOP: { task: string; from: Minutes; items: ShopItem[] } = {
  task: 'window',
  from: 27,
  items: ([['Rope', 15, 27.4], ['Lamp', 40, 28], ['Oars', 60, 28.6], ['Net', 25, 29.2], ['Boots', 80, 29.8], ['Kite', 35, 30.4], ['Map', 20, 31.3], ['Bell', 45, 31.8], ['Drum', 70, 32.3], ['Flag', 10, 32.8]] as [string, number, number][])
    .map(([name, price, at]) => ({ name, price, at })),
};

export function spotOf(room: Room, agent: string, at: Minutes): Spot {
  const home = HOMES[agent] ?? MIDDLE;
  const task = taskAt(room, agent, at);
  if (!task) return home;
  const t = localTime(task, at);
  return PATHS[task.id]?.findLast((p) => p.at <= t)?.spot ?? home;
}

export function centerOf(task: string | undefined): Spot {
  return CENTERS[task ?? ''] ?? MIDDLE;
}

export function needSpot(need: Need): Spot {
  return centerOf(need.about.find((id) => id.startsWith('task:'))?.slice(5));
}

export function areasAt(room: Room, at: Minutes) {
  const areas = room.touches.filter((t) => !t.uses && BOXES[t.part]).map((t) => ({
    id: `${t.task} ${t.part}`, task: t.task, box: BOXES[t.part], from: PATHS[t.task]?.[0].spot ?? MIDDLE, on: at >= t.from && (t.to === null || at < t.to),
  }));
  const done = room.tasks.find((t) => t.id === 'together')?.doneAt ?? null;
  if (done !== null) areas.push({ id: 'whole', task: 'together', box: WHOLE, from: [240, 120, 0], on: at >= done });
  return areas;
}
