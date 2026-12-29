import { taskAt } from './clock';
import type { Card, Command, EventKind, Minutes, Need, Room, RoomSource, SpanKind, Spot, Task, TaskState } from './types';

const NOW = 32.6;
const SPEED = 1 / 6;

interface Beat {
  after: Minutes;
  run: () => void;
}

const card = (c: Partial<Card>): Card => ({
  make: '', why: '', where: '', uses: '', looks: '', done: '', avoid: '', waits: 'Nothing', ...c,
});

const span = (agent: string, from: number, to: number | null, kind: SpanKind, text: string) => ({ agent, from, to, kind, text });
const step = (agent: string, at: number, text: string) => ({ agent, at, text });
const event = (at: number, who: string, text: string, kind: EventKind = 'note', spot?: Spot) => ({ at, who, text, kind, spot });

const PLAZA: Spot = [216, 152, 1.3];
const SLAB: Spot = [77, 282.4, -9];
const UNDER_WINDOW: Spot = [213, 40, 0.4];
const COUNTER: Spot = [312, 86, 2.2];

function initial(): Room {
  return {
    name: 'Shop with 10 items',
    code: 'FERN-2291',
    me: 'misty',
    boss: 'misty',
    start: 10,
    playtest: 'misty',
    agents: [
      { id: 'misty', tool: 'Claude Code', paused: false, home: [196, 176, 0.4], shirt: '#d8743c', hair: '#2a2320' },
      { id: 'kai', tool: 'Codex', paused: false, home: [208, 60, 0.4], shirt: '#8a68c9', hair: '#1d1b22' },
      { id: 'noor', tool: 'Claude Code', paused: false, home: [236, 128, 0.4], shirt: '#4f7dc4', hair: '#4a3325' },
      { id: 'ren', tool: 'Codex', paused: false, home: [206, 172, 0.4], shirt: '#5aa869', hair: '#262a33' },
    ],
    tasks: [
      {
        id: 'server', title: 'Shop server', agent: 'misty', state: 'doing', note: '4 of 5 tests', waits: [],
        card: card({ make: 'The script that sells items', why: 'Players need somewhere to spend coins', where: 'ServerScriptService.ShopServer', uses: 'CoinService', looks: 'Script only', done: '5 of 5 tests pass', avoid: 'StarterGui, player data' }),
        runs: [{ from: 12, to: null }], doneAt: null, path: [{ at: 12, spot: SLAB }],
      },
      {
        id: 'window', title: 'Shop window', agent: 'kai', state: 'waiting', note: 'waits for misty', waits: ['server'],
        card: card({ make: 'A window with 10 items', why: 'Players need somewhere to spend coins', where: 'StarterGui.Shop', uses: 'BuyItem from misty', looks: 'Wood frame, paper tiles', done: 'Buying takes coins and adds the item', avoid: 'ShopServer, player data', waits: 'Shop server' }),
        runs: [{ from: 24, to: 31 }], doneAt: null, path: [{ at: 24, spot: UNDER_WINDOW }],
      },
      {
        id: 'building', title: 'Shop building', agent: 'noor', state: 'doing', note: 'placing parts', waits: [],
        card: card({ make: 'A shop players can walk into', why: 'The town has nowhere to buy things', where: 'Workspace.Town.Shop', uses: 'Nothing from the others', looks: 'Cream walls, wood floor', done: 'Doors fit a player and walls have no gaps', avoid: 'The plaza and the roads' }),
        runs: [{ from: 16, to: null }], doneAt: null,
        path: [
          { at: 16, spot: [292, 104, 0.2] }, { at: 17.8, spot: [272, 78, 2.2] }, { at: 20.6, spot: [312, 74, 2.2] },
          { at: 24.6, spot: [272, 66, 2.2] }, { at: 26.6, spot: [300, 64, 2.2] }, { at: 28.6, spot: [314, 70, 2.2] },
          { at: 30.4, spot: [264, 72, 2.2] }, { at: 31.4, spot: COUNTER }, { at: 33.6, spot: [272, 98, 0.2] },
          { at: 35, spot: [308, 104, 0.2] }, { at: 36.2, spot: [290, 108, 0.2] },
        ],
      },
      {
        id: 'coins', title: 'Coin pickups', agent: 'ren', state: 'review', note: 'handed in', waits: [],
        card: card({ make: 'Coins around the fountain', why: 'Players need coins to spend', where: 'Workspace.Town.Plaza', uses: 'CoinService', looks: 'Gold, spinning slowly', done: '6 of 6 tests pass', avoid: 'ShopServer, player data' }),
        runs: [{ from: 12.4, to: 32.3 }], doneAt: null,
        path: [
          { at: 12.4, spot: [210, 168, 1.3] }, { at: 13.8, spot: [184, 113, 1.3] }, { at: 14.6, spot: [232, 114, 1.3] },
          { at: 16, spot: [186, 133, 1.3] }, { at: 16.6, spot: [235, 134, 1.3] }, { at: 17.4, spot: [186, 146, 1.3] },
          { at: 18.2, spot: [208, 150, 1.3] }, { at: 19.4, spot: [234, 144, 1.3] }, { at: 20.6, spot: PLAZA },
          { at: 28.8, spot: [176, 152, 1.3] }, { at: 30.2, spot: [232, 156, 1.3] }, { at: 32.2, spot: PLAZA },
        ],
      },
      {
        id: 'lamps', title: 'Harbour lamps', agent: null, state: 'open', note: 'nobody', waits: [],
        card: card({ make: 'Lamps along the dock', why: 'The dock is too dark at night', where: 'Workspace.Town.Dock', uses: 'DayNight', looks: 'Same as the plaza lamps', done: 'Every plank is lit at midnight', avoid: 'The boats' }),
        runs: [], doneAt: null,
        path: [{ at: 0, spot: [210, 222, 0.4] }, { at: 0.9, spot: [207, 236, 0.3] }, { at: 2, spot: [213, 254, 0.3] }, { at: 3.1, spot: [207, 270, 0.3] }],
      },
      {
        id: 'together', title: 'Test together', agent: null, state: 'waiting', note: 'waits for 3 tasks', waits: ['server', 'window', 'building'],
        card: card({ make: 'One playtest of the whole shop', done: 'All three parts work together' }),
        runs: [], doneAt: null, path: [],
      },
    ],
    claims: [
      { id: 'plaza', task: 'coins', box: [166, 96, 254, 162], from: 12.4, to: null },
      { id: 'shop', task: 'building', box: [248, 38, 332, 106], from: 16, to: null },
    ],
    spans: [
      span('misty', 12, 14.6, 'read', 'Read'), span('misty', 14.6, 24, 'edit', 'Wrote ShopServer'), span('misty', 24, 31, 'edit', 'Added currency'), span('misty', 31, null, 'test', 'Tests'),
      span('kai', 24, 27, 'read', 'Read the brief'), span('kai', 27, 31, 'edit', 'Shop window'), span('kai', 31, null, 'wait', 'Waits'),
      span('noor', 16, 17.8, 'read', 'Read'), span('noor', 17.8, 24.6, 'edit', 'Floor'), span('noor', 24.6, null, 'edit', 'Walls and shelves'),
      span('ren', 12.4, 13.8, 'read', 'Read'), span('ren', 13.8, 20.4, 'edit', 'Placed 9 coins'), span('ren', 20.4, 22.4, 'test', 'Tests'), span('ren', 22.4, 28.8, 'edit', 'CoinPickup script'), span('ren', 28.8, 30.2, 'refused', 'Refused'), span('ren', 30.2, 32.3, 'edit', 'Cleanup'),
    ],
    steps: [
      step('misty', 10, 'Not started'), step('misty', 12, 'Reading'), step('misty', 14.6, 'Writing ShopServer'), step('misty', 31, 'Testing, 4 of 5'),
      step('kai', 10, 'Not started'), step('kai', 24, 'Reading'), step('kai', 27, 'Building the window'), step('kai', 31, 'Waits for misty'),
      step('noor', 10, 'Not started'), step('noor', 16, 'Reading'), step('noor', 17.8, 'Laying the floor'), step('noor', 24.6, 'Building walls'), step('noor', 31, 'Building the counter'), step('noor', 32, 'Placing parts'),
      step('ren', 10, 'Not started'), step('ren', 12.4, 'Reading'), step('ren', 13.8, 'Placing coins'), step('ren', 20.4, 'Testing'), step('ren', 22.4, 'Writing CoinPickup'), step('ren', 28.8, 'Refused'), step('ren', 30.2, 'Cleaning up'), step('ren', 32.3, 'Handed in'),
    ],
    events: [
      event(12, 'misty', 'took ShopServer'), event(12.4, 'ren', 'took the plaza'), event(16, 'noor', 'took 84 by 68 studs for the shop'),
      event(17.8, 'noor', 'started the floor'), event(19.4, 'ren', 'placed the ninth coin'), event(22.4, 'ren', 'passed 6 of 6 tests'),
      event(24, 'misty', 'gave kai BuyItem', 'contract'), event(27, 'kai', 'repeated the task back'),
      event(28.8, 'ren', 'tried ShopServer, misty has it', 'refused', SLAB), event(30.2, 'ren', 'moved 2 trees nobody claimed'),
      event(31, 'misty', 'added currency to BuyItem', 'contract'), event(32, 'noor', 'finished the counter'),
      event(32.3, 'ren', 'handed in Coin pickups', 'handed', [210, 129, 0]),
    ],
    needs: [
      {
        id: 'coins', kind: 'review', title: 'Coin pickups', brief: 'ren, handed in 14:32', text: 'ren handed it in at 14:32 and every test passed.', agent: 'ren', spot: [210, 129, 0],
        checks: ['A coin gives 1', 'A coin disappears once', 'Two players, one winner', 'Coins come back after 30 s', 'Coins save on leave', 'None outside the plaza'],
        choices: [{ id: 'accept', label: 'Accept', main: true }, { id: 'back', label: 'Send back', asks: true }],
      },
      {
        id: 'stuck', kind: 'stuck', title: 'misty and kai are stuck', brief: 'Since 14:31', text: 'misty needs kai’s window to run the last test. kai needs that test to pass before buying works.', agent: 'misty', spot: [77, 282, -9], checks: [],
        choices: [{ id: 'misty', label: 'misty goes first', main: true }, { id: 'kai', label: 'kai goes first' }],
      },
      {
        id: 'rule', kind: 'rule', title: 'Snap shop parts to 1 stud', brief: 'A rule from noor', text: 'noor wants this as a rule for everyone.', agent: 'noor', spot: [290, 72, 2], checks: [],
        choices: [{ id: 'yes', label: 'Make it a rule', main: true }, { id: 'no', label: 'No' }],
      },
    ],
    window: {
      task: 'window', spot: [213, 40, 34], from: 27,
      items: [['Rope', 15, 27.4], ['Lamp', 40, 28], ['Oars', 60, 28.6], ['Net', 25, 29.2], ['Boots', 80, 29.8], ['Kite', 35, 30.4], ['Map', 20, 31.3], ['Bell', 45, 31.8], ['Drum', 70, 32.3], ['Flag', 10, 32.8]]
        .map(([name, price, at]) => ({ name: name as string, price: price as number, at: at as number })),
    },
  };
}

export class SampleSource implements RoomSource {
  private data = initial();
  private t = NOW;
  private view: Room = structuredClone(this.data);
  private listeners = new Set<() => void>();
  private beats = new Map<string, Beat[]>();

  constructor() {
    this.beats.set('building', this.finishBuilding());
  }

  room() {
    return this.view;
  }

  now() {
    return this.t;
  }

  subscribe(changed: () => void) {
    this.listeners.add(changed);
    return () => this.listeners.delete(changed);
  }

  start() {
    let last = performance.now();
    let raf = 0;
    const frame = (time: number) => {
      this.advance((Math.min(200, time - last) / 1000) * SPEED);
      last = time;
      raf = requestAnimationFrame(frame);
    };
    raf = requestAnimationFrame(frame);
    return () => cancelAnimationFrame(raf);
  }

  advance(minutes: Minutes) {
    let left = minutes;
    let guard = 0;
    while (left > 1e-9 && guard++ < 500) {
      const live = this.data.tasks.filter((t) => this.running(t) && this.beats.get(t.id)?.length);
      if (!live.length) return;
      const dt = Math.min(left, ...live.map((t) => this.beats.get(t.id)![0].after));
      this.t += dt;
      left -= dt;
      const due: Beat[] = [];
      for (const task of live) {
        const queue = this.beats.get(task.id)!;
        queue[0].after -= dt;
        if (queue[0].after <= 1e-9) due.push(queue.shift()!);
      }
      for (const beat of due) beat.run();
      if (due.length) this.emit();
    }
  }

  async send(command: Command) {
    const d = this.data;
    switch (command.do) {
      case 'decide':
        this.decide(command.need, command.choice, command.reason?.trim() ?? '');
        break;
      case 'pause':
        this.pause(command.agent, command.paused);
        this.log(d.me, `${command.paused ? 'paused' : 'resumed'} ${command.agent}`);
        break;
      case 'pauseAll':
        for (const a of d.agents) this.pause(a.id, command.paused);
        this.log(d.me, `${command.paused ? 'paused' : 'resumed'} everyone`);
        break;
      case 'assign':
        this.assign(command.task, command.agent);
        break;
      case 'message':
        this.log(d.me, `told ${command.agent}: ${command.text}`, 'message');
        break;
      case 'handOver':
        d.boss = command.to;
        this.log(d.me, command.to === d.me ? 'took over as boss' : `made ${command.to} the boss`);
        break;
      case 'addTask': {
        const id = `task-${d.tasks.length}`;
        d.tasks.push({ id, title: command.title, agent: null, state: 'open', note: 'nobody', waits: [], card: command.card, runs: [], doneAt: null, path: [] });
        this.log(d.me, `added ${command.title}`);
        break;
      }
    }
    this.emit();
  }

  private emit() {
    this.view = structuredClone(this.data);
    for (const l of this.listeners) l();
  }

  private task(id: string): Task {
    const task = this.data.tasks.find((t) => t.id === id);
    if (!task) throw new Error(`No task called ${id}`);
    return task;
  }

  private agent(id: string | null) {
    return this.data.agents.find((a) => a.id === id);
  }

  private running(task: Task) {
    return task.state === 'doing' && !!task.agent && !this.agent(task.agent)?.paused;
  }

  private log(who: string, text: string, kind: EventKind = 'note', spot?: Spot) {
    this.data.events.push({ at: this.t, who, text, kind, spot });
  }

  private say(agent: string | null, text: string) {
    if (agent) this.data.steps.push({ agent, at: this.t, text });
  }

  private closeSpan(agent: string) {
    for (const s of this.data.spans) if (s.agent === agent && s.to === null) s.to = this.t;
  }

  private work(agent: string | null, kind: SpanKind, text: string) {
    if (!agent) return;
    this.closeSpan(agent);
    this.data.spans.push({ agent, from: this.t, to: null, kind, text });
  }

  private open(task: Task) {
    if (!task.runs.length || task.runs.at(-1)!.to !== null) task.runs.push({ from: this.t, to: null });
  }

  private close(task: Task) {
    const run = task.runs.at(-1);
    if (run && run.to === null) run.to = this.t;
  }

  private set(task: Task, state: TaskState, note: string) {
    task.state = state;
    task.note = note;
    if (this.running(task)) this.open(task);
    else this.close(task);
  }

  private pause(id: string, paused: boolean) {
    const agent = this.agent(id);
    if (!agent || agent.paused === paused) return;
    agent.paused = paused;
    for (const task of this.data.tasks) if (task.agent === id && task.state === 'doing') this.set(task, 'doing', task.note);
    if (!paused) this.next(id);
  }

  private assign(taskId: string, to: string) {
    const task = this.task(taskId);
    const from = task.agent;
    if (from === to) return;
    this.log(this.data.me, `gave ${to} ${task.title}`);
    this.close(task);
    task.agent = to;
    task.state = 'queued';
    task.note = 'up next';
    if (from) {
      this.closeSpan(from);
      this.say(from, 'Free');
      this.next(from);
    }
    this.next(to);
  }

  private next(id: string) {
    const agent = this.agent(id);
    if (!agent || agent.paused || this.data.tasks.some((t) => t.agent === id && ['doing', 'waiting'].includes(t.state))) return;
    const task = this.data.tasks.find((t) => t.agent === id && t.state === 'queued');
    if (!task) return;
    if (!this.beats.has(task.id)) this.beats.set(task.id, task.id === 'lamps' ? this.buildLamps() : this.anyTask(task));
    this.set(task, 'doing', 'working');
    this.say(id, `Working on ${task.title}`);
    this.work(id, 'edit', task.title);
  }

  private handIn(id: string, checks: string[], spot: Spot) {
    const task = this.task(id);
    const agent = task.agent!;
    this.closeSpan(agent);
    this.say(agent, 'Handed in');
    this.set(task, 'review', 'handed in');
    this.log(agent, `handed in ${task.title}`, 'handed', spot);
    const time = `14:${String(Math.floor(this.t)).padStart(2, '0')}`;
    const need: Need = {
      id, kind: 'review', title: task.title, brief: `${agent}, handed in ${time}`, text: `${agent} handed it in at ${time} and every test passed.`, agent, spot, checks,
      choices: [{ id: 'accept', label: 'Accept', main: true }, { id: 'back', label: 'Send back', asks: true }],
    };
    this.data.needs.push(need);
    this.next(agent);
  }

  private decide(needId: string, choice: string, reason: string) {
    const d = this.data;
    const need = d.needs.find((n) => n.id === needId);
    if (!need) return;
    d.needs = d.needs.filter((n) => n !== need);
    if (need.kind === 'review' && choice === 'accept') this.accept(need);
    if (need.kind === 'review' && choice === 'back') this.sendBack(need, reason);
    if (need.kind === 'stuck') this.unstick(choice);
    if (need.kind === 'rule') this.log(d.me, choice === 'yes' ? 'made snapping to 1 stud a rule' : 'turned down the rule from noor', 'message');
    if (need.kind === 'test') this.testTogether();
  }

  private accept(need: Need) {
    const d = this.data;
    const task = this.task(need.id);
    this.set(task, 'done', `${need.agent}, done`);
    task.doneAt = this.t;
    for (const c of d.claims) if (c.task === task.id && c.to === null) c.to = this.t;
    this.log(d.me, `accepted ${task.title}`, 'accepted', need.spot);
    if (!taskAt(d, need.agent, this.t)) this.say(need.agent, 'Free');
    this.next(need.agent);
    const together = this.task('together');
    const left = together.waits.filter((id) => this.task(id).state !== 'done').length;
    together.note = left ? `waits for ${left} ${left === 1 ? 'task' : 'tasks'}` : 'ready';
    if (!left && together.state === 'waiting') {
      together.state = 'review';
      d.needs.push({
        id: 'together', kind: 'test', title: 'Test it together', brief: 'All three parts are in', text: 'The server, the window and the building are all accepted. One playtest runs the whole shop.', checks: [], agent: d.me, spot: [240, 120, 0],
        choices: [{ id: 'run', label: 'Start the playtest', main: true }],
      });
    }
  }

  private sendBack(need: Need, reason: string) {
    const task = this.task(need.id);
    const agent = task.agent!;
    this.log(this.data.me, `sent back ${task.title}${reason ? `: ${reason}` : ''}`, 'message');
    this.beats.set(task.id, [
      { after: 1, run: () => { this.say(agent, 'Testing'); this.work(agent, 'test', 'Tests'); } },
      { after: 1, run: () => this.handIn(task.id, need.checks, need.spot) },
    ]);
    for (const other of this.data.tasks) {
      if (other.agent === agent && other.state === 'doing') this.set(other, 'queued', 'up next');
    }
    this.set(task, 'doing', 'fixing it');
    this.say(agent, 'Fixing it');
    this.work(agent, 'edit', 'Fixes');
  }

  private unstick(first: string) {
    const d = this.data;
    const server = this.task('server');
    const win = this.task('window');
    const tests = ['BuyItem takes the right coins', 'Not enough coins is refused', 'Amount is capped at 99', 'Currency is checked', 'The window can call it'];
    const looks = ['All 10 items show', 'Prices match the server', 'Buying takes coins', 'Buying adds the item'];
    const serverDone = (after: Minutes, then: () => void): Beat[] => [
      { after, run: () => { this.say(server.agent, 'Testing, 5 of 5'); server.note = '5 of 5 tests'; this.log(server.agent!, 'passed 5 of 5 tests', 'contract'); then(); } },
      { after: 0.5, run: () => this.handIn('server', tests, [77, 282, -9]) },
    ];
    const windowDone = (after: Minutes): Beat[] => [{ after, run: () => this.handIn('window', looks, [213, 40, 10]) }];
    const resume = () => {
      this.set(win, 'doing', 'adding items');
      this.say(win.agent, 'Adding the last 4 items');
      this.work(win.agent, 'edit', 'Last 4 items');
    };
    this.log(d.me, `told ${first} to go first`, 'message');
    if (first === 'misty') {
      this.beats.set('server', serverDone(0.8, resume));
      this.beats.set('window', windowDone(2.4));
    } else {
      resume();
      this.beats.set('window', windowDone(2.4));
      this.beats.set('server', serverDone(2.6, () => {}));
    }
  }

  private testTogether() {
    const task = this.task('together');
    task.state = 'done';
    task.doneAt = this.t;
    task.note = 'passed';
    this.data.claims.push({ id: 'town', task: 'together', box: [-20, -20, 440, 300], from: this.t, to: null });
    this.log(this.data.me, 'ran the shop with everyone in it', 'finale', [240, 120, 0]);
  }

  private finishBuilding(): Beat[] {
    const say = (text: string) => this.say(this.task('building').agent, text);
    return [
      { after: 0.8, run: () => { say('Raising the roof'); this.work(this.task('building').agent, 'edit', 'Roof'); } },
      { after: 2.4, run: () => { say('Hanging the sign'); this.log(this.task('building').agent!, 'raised the roof'); } },
      { after: 1, run: () => { say('Testing'); this.work(this.task('building').agent, 'test', 'Tests'); } },
      { after: 0.6, run: () => this.handIn('building', ['A player fits the door', 'No gaps in the walls', 'Nothing on the road', 'Every part is anchored'], [290, 72, 2]) },
    ];
  }

  private buildLamps(): Beat[] {
    this.data.claims.push({ id: 'dock', task: 'lamps', box: [196, 222, 224, 284], from: this.t, to: null });
    this.log(this.task('lamps').agent!, 'took the dock');
    return [{ after: 4.4, run: () => this.handIn('lamps', ['Every plank is lit at midnight', 'Lamps follow DayNight', 'The boats still fit'], [210, 250, 0]) }];
  }

  private anyTask(task: Task): Beat[] {
    return [
      { after: 1, run: () => { this.say(task.agent, 'Building'); this.log(task.agent!, 'repeated the task back'); } },
      { after: 3, run: () => this.handIn(task.id, [task.card.done], [210, 129, 0]) },
    ];
  }
}
