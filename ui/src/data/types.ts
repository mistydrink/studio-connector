export type Minutes = number;

export interface Agent {
  id: string;
  tool: string;
  paused: boolean;
  color: string;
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
  base: Minutes;
}

export interface Part {
  id: string;
  name: string;
  group: string;
  locked?: boolean;
  count?: { task: string; one: string; many: string; each: number; at: Minutes[] };
}

export interface Touch {
  task: string;
  part: string;
  from: Minutes;
  to: Minutes | null;
  uses?: boolean;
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
  task?: string;
  part?: string;
  to?: string;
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
  about: string[];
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
  groups: string[];
  parts: Part[];
  touches: Touch[];
  steps: Step[];
  events: RoomEvent[];
  needs: Need[];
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
