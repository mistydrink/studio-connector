export type Minutes = number;
export type Spot = [x: number, y: number, z: number];
export type Box = [x0: number, y0: number, x1: number, y1: number];

export interface Agent {
  id: string;
  tool: string;
  paused: boolean;
  home: Spot;
  shirt: string;
  hair: string;
}

export interface Card {
  make: string;
  why: string;
  where: string;
  uses: string;
  looks: string;
  done: string;
  avoid: string;
  waits: string;
}

export type TaskState = 'open' | 'queued' | 'doing' | 'waiting' | 'review' | 'done';

export interface Run {
  from: Minutes;
  to: Minutes | null;
}

export interface Task {
  id: string;
  title: string;
  agent: string | null;
  state: TaskState;
  note: string;
  waits: string[];
  card: Card;
  runs: Run[];
  doneAt: Minutes | null;
  path: { at: Minutes; spot: Spot }[];
}

export interface Claim {
  id: string;
  task: string;
  box: Box;
  from: Minutes;
  to: Minutes | null;
}

export type SpanKind = 'read' | 'edit' | 'test' | 'wait' | 'refused';

export interface Span {
  agent: string;
  from: Minutes;
  to: Minutes | null;
  kind: SpanKind;
  text: string;
}

export interface Step {
  agent: string;
  at: Minutes;
  text: string;
}

export type EventKind = 'note' | 'refused' | 'contract' | 'handed' | 'accepted' | 'message' | 'finale';

export interface RoomEvent {
  at: Minutes;
  who: string;
  text: string;
  kind: EventKind;
  spot?: Spot;
}

export interface Choice {
  id: string;
  label: string;
  main?: boolean;
  asks?: boolean;
}

export interface Need {
  id: string;
  kind: 'review' | 'stuck' | 'rule' | 'test';
  title: string;
  brief: string;
  text: string;
  checks: string[];
  choices: Choice[];
  agent: string;
  spot: Spot;
}

export interface ShopItem {
  name: string;
  price: number;
  at: Minutes;
}

export interface Room {
  name: string;
  code: string;
  me: string;
  boss: string;
  start: Minutes;
  playtest: string;
  agents: Agent[];
  tasks: Task[];
  claims: Claim[];
  spans: Span[];
  steps: Step[];
  events: RoomEvent[];
  needs: Need[];
  window: { task: string; spot: Spot; from: Minutes; items: ShopItem[] };
}

export type Command =
  | { do: 'decide'; need: string; choice: string; reason?: string }
  | { do: 'pause'; agent: string; paused: boolean }
  | { do: 'pauseAll'; paused: boolean }
  | { do: 'assign'; task: string; agent: string }
  | { do: 'message'; agent: string; text: string }
  | { do: 'handOver'; to: string }
  | { do: 'addTask'; title: string; card: Card };

export interface RoomSource {
  room(): Room;
  now(): Minutes;
  subscribe(changed: () => void): () => void;
  send(command: Command): Promise<void>;
  start(): () => void;
}
