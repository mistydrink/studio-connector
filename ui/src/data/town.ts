import type { V3 } from '../world/math';
import { Mat, Mesh, type Birth } from '../world/mesh';

export interface Scene {
  mesh: Float32Array;
  births: Birth[];
  tracks: string[];
  lamps: { spot: V3; at: number; track: number }[];
  slabs: { name: string; spot: V3; locked: boolean }[];
  middle: [number, number];
}

export const TRACKS = ['server', 'window', 'building', 'coins', 'lamps'];
const [SERVER, , BUILDING, COINS, LAMPS] = [0, 1, 2, 3, 4];

const COINS_AT: [number, number, number][] = [
  [179, 109, 13.8], [193, 107, 14.4], [238, 111, 15.2], [181, 130, 16], [241, 131, 16.6],
  [180, 150, 17.4], [196, 154, 18], [224, 153, 18.6], [239, 148, 19.4],
];

const KEEP_CLEAR = [
  [14, 22, 54, 46], [78, 16, 58, 50], [144, 24, 46, 42], [352, 18, 54, 52], [354, 88, 50, 44], [18, 156, 56, 48],
  [88, 160, 50, 44], [268, 168, 58, 44], [342, 162, 52, 46], [244, 34, 94, 70], [162, 92, 96, 74],
];

export function buildTown(): Scene {
  const m = new Mesh();
  const lamps: Scene['lamps'] = [];
  let sd = 11;
  const rnd = () => (sd = (sd * 16807) % 2147483647) / 2147483647;

  for (let i = 0; i < 14; i++) {
    for (let j = 0; j < 8; j++) m.tile(i * 30, j * 28.25, -30, 30, 28.25, 30, '#6f9d52', [0, 0, 420, 226]);
    m.box(i * 30, 224, -8, 30, 3, 8.2, '#cdbb93');
    m.box(i * 30, 119, 0, 30, 20, 0.35, '#b3aa9a');
    if (i < 5 || i > 8) m.box(10 + i * 30, 128.4, 0.35, 12, 1.2, 0.1, '#d9d2c4');
    m.with({ mat: Mat.water }, () => {
      for (let j = 0; j < 2; j++) m.tile(i * 30, 226 + j * 27, -30, 30, 27, 23, '#3f8fae', [0, 0, 420, 280]);
    });
  }
  for (let j = 0; j < 8; j++) if (j !== 4) m.box(200, j * 28.25, 0, 20, 28.25, 0.36, '#b3aa9a');
  m.box(200, 113, 0, 20, 6, 0.36, '#b3aa9a');
  m.box(200, 139, 0, 20, 2.25, 0.36, '#b3aa9a');

  m.box(166, 96, 0, 88, 66, 0.9, '#a79d8b');
  for (let i = 0; i < 14; i++) for (let j = 0; j < 10; j++) {
    m.box(168.3 + i * 6, 98.4 + j * 6.2, 0.9, 5.6, 5.7, 0.35, (i * 7 + j * 5) % 4 ? '#d6ccb9' : '#c8bda8');
  }

  const house = (x: number, y: number, w: number, d: number, h: number, c: string, r: string) =>
    m.with({ pivot: [x + w / 2, y + d / 2, 0] }, () => {
      m.box(x - 1, y - 1, 0, w + 2, d + 2, 1.5, '#9b968c');
      m.box(x, y, 1.5, w, d, h, c);
      m.gable(x - 4, y - 4, h + 1.5, w + 8, d + 8, d * 0.42, r);
      m.box(x - 4, y - 4, h + 0.7, w + 8, d + 8, 0.9, '#ece4d2');
      m.box(x + w * 0.7, y + d * 0.25, h + 4, 5, 5, d * 0.42 + 2, '#9b6a55');
      for (const a of [x + 4, x + w - 12]) {
        m.box(a - 0.8, y + d, h * 0.42, 9.6, 0.7, 9.6, '#f3ecdc');
        m.box(a, y + d + 0.5, h * 0.42 + 0.8, 3.7, 0.5, 8, '#5f8fa8');
        m.box(a + 4.3, y + d + 0.5, h * 0.42 + 0.8, 3.7, 0.5, 8, '#5f8fa8');
      }
      m.box(x + w / 2 - 4, y + d, 1.5, 8, 0.8, 13, '#7c4f35');
      m.box(x + w / 2 - 6, y + d, 0, 12, 5, 1.5, '#b5ada0');
      for (const a of [y + 6, y + d - 14]) {
        m.box(x + w, a, h * 0.42, 0.7, 8, 8.6, '#f3ecdc');
        m.box(x + w + 0.5, a + 0.8, h * 0.42 + 0.8, 0.5, 6.4, 7, '#5f8fa8');
      }
    });
  house(18, 26, 44, 36, 22, '#e2d2ae', '#b5563c');
  house(82, 20, 48, 40, 26, '#cfd8da', '#4c6780');
  house(148, 28, 36, 32, 19, '#ead9b9', '#b5563c');
  house(356, 22, 44, 42, 28, '#ddceb0', '#80503f');
  house(358, 92, 40, 34, 20, '#cfd8da', '#4c6780');
  house(22, 160, 46, 36, 22, '#cfd8da', '#4c6780');
  house(92, 164, 40, 32, 18, '#e2d2ae', '#b5563c');
  house(272, 172, 48, 32, 20, '#ddceb0', '#80503f');
  house(346, 166, 42, 34, 22, '#ead9b9', '#b5563c');

  m.with({ pivot: [210, 129, 1.2] }, () => {
    m.cyl(210, 129, 1.2, 13, 3.4, '#b9bfbf', 28);
    m.cyl(210, 129, 4, 2.4, 8, '#cbd0cf', 14, 1.7);
    m.cyl(210, 129, 12, 5.4, 1.6, '#b9bfbf', 20, 6.2);
    m.cyl(210, 129, 13.6, 1.2, 3, '#cbd0cf', 10, 0.6);
    m.with({ mat: Mat.water }, () => m.cyl(210, 129, 4.6, 11.4, 0.2, '#62acc4', 28));
  });

  const lamp = (x: number, y: number, z: number, at = 0, track = 0) => {
    lamps.push({ spot: [x, y, z + 17.4], at, track });
    m.with({ pivot: [x, y, z], at, track }, () => {
      m.cyl(x, y, z, 1.5, 1.4, '#3c4247', 10);
      m.cyl(x, y, z + 1.4, 0.55, 14, '#3c4247', 8);
      m.with({ mat: Mat.lamp }, () => m.box(x - 1.7, y - 1.7, z + 15.4, 3.4, 3.4, 4, '#fff0c8'));
      m.box(x - 2.2, y - 2.2, z + 19.4, 4.4, 4.4, 0.9, '#3c4247');
    });
  };
  for (const [x, y] of [[172, 102], [248, 102], [172, 155], [248, 155]]) lamp(x, y, 1.2);
  [[201.5, 231], [218.5, 239], [201.5, 249], [218.5, 257], [201.5, 267], [218.5, 275]].forEach(([x, y], i) => lamp(x, y, 0.2, 0.9 + i * 0.55, LAMPS));

  COINS_AT.forEach(([x, y, at], i) => m.with({ at, track: COINS, mat: Mat.coin, seed: i * 0.7 }, () => m.coin(x, y, 5.6, 3.3, 0.7, '#ffc62e')));

  m.with({ track: BUILDING }, () => {
    const put = (at: number, x: number, y: number, z: number, w: number, d: number, h: number, c: string) =>
      m.with({ at }, () => m.box(x, y, z, w, d, h, c));
    const wall = '#ecdcb8', wood = '#8a5d3b';
    put(17.2, 256, 44, 0, 70, 52, 1.4, '#a8a198');
    for (let i = 0; i < 12; i++) put(18.4 + i * 0.42, 257 + i * 5.7, 45, 1.4, 5.4, 50, 0.8, i % 3 ? '#b98a58' : '#ab7c4c');
    let t = 24.6;
    for (let i = 0; i < 6; i++) put((t += 0.42), 257 + i * 11.4, 45, 2.2, 11.2, 3, 11, wall);
    for (let i = 0; i < 6; i++) if (i !== 1 && i !== 4) put((t += 0.36), 257 + i * 11.4, 45, 13.2, 11.2, 3, 8.5, wall);
    put((t += 0.3), 257, 48, 2.2, 3, 22, 11, wall);
    put((t += 0.3), 257, 70, 2.2, 3, 24, 11, wall);
    put((t += 0.3), 322, 48, 2.2, 3, 24, 11, wall);
    for (const x of [257, 322]) put((t += 0.2), x, 91, 2.2, 3, 3, 20, wood);
    put(31.1, 268, 76, 2.2, 34, 7, 6.5, wood);
    put(31.4, 267, 75, 8.7, 36, 9, 1, '#d8b483');
    const goods = ['#d85f4a', '#4b8fc9', '#e6b23a', '#6aa35a'];
    for (let i = 0; i < 4; i++) {
      put(29.6 + i * 0.25, 266 + i * 13, 53, 2.2, 10, 5, 0.8, wood);
      put(29.6 + i * 0.25, 266 + i * 13, 53, 7, 10, 5, 0.8, wood);
      put(30.4 + i * 0.2, 267 + i * 13, 54, 3, 3.4, 3.4, 3, goods[i]);
      put(30.6 + i * 0.2, 271.6 + i * 13, 54, 7.8, 3.4, 3.4, 3, goods[3 - i]);
    }
    put(33.5, 257, 91, 22.2, 68, 3, 2, wood);
    put(33.7, 257, 45, 21.7, 68, 3, 2.5, wood);
    for (let i = 0; i < 5; i++) put(33.9 + i * 0.16, 258.4 + i * 15.9, 43, 24.2, 1.6, 54, 1.4, '#a9764a');
    for (let i = 0; i < 9; i++) {
      m.with({ at: 34.7 + i * 0.12 }, () => m.slope(255 + i * 8, 92, 23.4, 8, 13, 5, 0.6, i % 2 ? '#f6ead0' : '#c94f3d'));
    }
    put(36.1, 272, 93.6, 25.6, 38, 1.6, 10, '#7b4a2b');
    put(36.25, 273.4, 95.2, 27, 35.2, 0.5, 7.2, '#f7e8c9');
    for (let i = 0; i < 4; i++) put(36.4 + i * 0.07, 276.5 + i * 8, 95.7, 28.4, 4.4, 0.6, 4.4, goods[i]);
  });

  m.with({ pivot: [210, 253, -9] }, () => {
    m.box(200, 226, -3, 20, 54, 2.4, '#8a5d3b');
    for (let i = 0; i < 13; i++) m.box(199, 226.4 + i * 4.1, -0.6, 22, 3.5, 0.9, i % 3 ? '#b98a58' : '#ab7c4c');
    for (const y of [236, 256, 276]) for (const x of [199.4, 218.6]) m.box(x, y, -9, 2.2, 2.2, 12, '#6d4a30');
  });

  const boat = (x: number, y: number, c: string, seed: number) =>
    m.with({ mat: Mat.boat, seed, pivot: [x + 6, y + 13, -7] }, () => {
      m.box(x, y, -7, 12, 26, 3.4, c);
      m.box(x + 1, y + 1, -3.8, 10, 24, 0.5, '#d9c49c');
      m.box(x + 2, y + 15, -3.4, 8, 7, 5, '#efe8da');
      m.box(x + 1.4, y + 14.4, 1.6, 9.2, 8.2, 0.7, c);
    });
  boat(230, 244, '#c2553f', 0);
  boat(176, 250, '#efe8da', 2.1);

  const trees: [number, number][] = [];
  for (let g = 0; trees.length < 46 && g < 4000; g++) {
    const x = 8 + rnd() * 404, y = 8 + rnd() * 210;
    if ((y > 112 && y < 146) || (x > 193 && x < 227) || (x > 158 && x < 264 && y > 146 && y < 206)) continue;
    if (KEEP_CLEAR.some((b) => x > b[0] - 7 && x < b[0] + b[2] + 7 && y > b[1] - 7 && y < b[1] + b[3] + 9)) continue;
    if (trees.some((q) => (q[0] - x) ** 2 + (q[1] - y) ** 2 < 190)) continue;
    trees.push([x, y]);
  }
  for (const [x, y] of trees) m.with({ mat: Mat.leaf, pivot: [x, y, 0], seed: rnd() * 6 }, () => {
    const s = 0.8 + rnd() * 0.5;
    m.cyl(x, y, 0, 1.5 * s, 9 * s, '#73523a', 7, 1.1 * s);
    const c = ['#4f8246', '#5b8f49', '#477a47'][Math.floor(rnd() * 3)];
    m.blob(x, y, 14 * s, 7.4 * s, c, rnd);
    m.blob(x + 3 * s, y + 1.5 * s, 19 * s, 5.2 * s, c, rnd);
    if (rnd() > 0.4) m.blob(x - 4 * s, y - s, 17 * s, 4.8 * s, c, rnd);
  });
  for (let i = 0; i < 90; i++) {
    const x = 6 + rnd() * 408, y = 6 + rnd() * 212;
    if ((y > 114 && y < 144) || (x > 195 && x < 225) || KEEP_CLEAR.some((b) => x > b[0] - 2 && x < b[0] + b[2] + 2 && y > b[1] - 2 && y < b[1] + b[3] + 2)) continue;
    m.blob(x, y, 0.6, 1.1 + rnd() * 1.3, ['#5b8f49', '#7da75a', '#d9cfb8'][i % 3], rnd);
  }

  const slabs = ['ShopServer', 'CoinService', 'DayNight', 'PlayerData'].map((name, i) => {
    const x = 50 + i * 62;
    m.with({ mat: i ? Mat.plain : Mat.bright, seed: i + 1, pivot: [x + 27, 282.5, -26] }, () => m.box(x, 279.5, -26, 54, 6, 17, i ? '#8d9198' : '#f4f1ea'));
    return { name, spot: [x + 27, 285.6, -17.5] as V3, locked: name === 'PlayerData' };
  });

  let run = 0;
  const link = (from: V3, to: V3) => {
    const start = run;
    const length = Math.hypot(to[0] - from[0], to[1] - from[1], to[2] - from[2]);
    m.along = (p) => start + Math.min(length, Math.hypot(p[0] - from[0] - 0.8, p[1] - from[1], p[2] - from[2]));
    const lo = from.map((v, i) => Math.min(v, to[i])) as V3;
    const size = from.map((v, i) => Math.abs(v - to[i])) as V3;
    m.box(lo[0], lo[1], lo[2], Math.max(1.6, size[0]), Math.max(1.6, size[1]), Math.max(0.8, size[2]), '#ffffff');
    m.along = null;
    run += length;
  };
  m.with({ at: 23.9, track: SERVER, mat: Mat.link, pivot: [210, 129, 0] }, () => {
    link([77.2, 279.5, -6.6], [77.2, 227, -6.6]);
    link([77.2, 225.4, -6.6], [77.2, 225.4, 0.4]);
    link([77.2, 225, 0.4], [77.2, 146, 0.4]);
    link([77.2, 145.4, 0.4], [166, 145.4, 0.4]);
    run += 88;
    link([254, 145.4, 0.4], [289, 145.4, 0.4]);
    link([289, 146, 0.4], [289, 95, 0.4]);
  });

  return { mesh: new Float32Array(m.data), births: m.births, tracks: TRACKS, lamps, slabs, middle: [210, 129] };
}
