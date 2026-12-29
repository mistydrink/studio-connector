import type { Minutes, RoomEvent } from './data/types';

export type MapKind = 'mind' | 'town';

export interface MapView {
  moved: boolean;
  aim(life?: number): void;
  react(e: RoomEvent): void;
  passed?(before: Minutes): void;
  decided?(finale: boolean): void;
  destroy(): void;
}

const KEY = 'studio-connector-map';

export function savedMap(): MapKind {
  try {
    return localStorage.getItem(KEY) === 'town' ? 'town' : 'mind';
  } catch {
    return 'mind';
  }
}

export function saveMap(kind: MapKind) {
  try {
    localStorage.setItem(KEY, kind);
  } catch {
    return;
  }
}
