import { taskAt } from './clock';
import type { Card, Command, EventKind, Minutes, Need, Room, RoomEvent, RoomSource, Task, TaskState } from './types';

const NOW = 32.6;
const SPEED = 1 / 6;

interface Beat {
  after: Minutes;
  run: () => void;
}

const card = (c: Partial<Card>): Card => ({
  make: '', why: '', where: '', uses: '', looks: '', done: '', avoid: '', waits: 'Nothing', ...c,
});

const step = (agent: string, at: number, text: string) => ({ agent, at, text });
const event = (at: number, who: string, text: string, task?: string, part?: string, kind: EventKind = 'note', to?: string): RoomEvent => ({ at, who, text, kind, task, part, to });

const every = (from: number, to: number, gap: number) => Array.from({ length: Math.floor((to - from) / gap + 1e-6) + 1 }, (_, i) => from + i * gap);

function initial(): Room {
  return {
    name: 'Shop with 10 items',
    code: 'FERN-2291',
    me: 'misty',
    boss: 'misty',
    start: 10,
    playtest: 'misty',
    agents: [
      { id: 'misty', tool: 'Claude Code', paused: false, color: '#f0935a', hair: '#2a2320' },
      { id: 'kai', tool: 'Codex', paused: false, color: '#a78bfa', hair: '#1d1b22' },
      { id: 'noor', tool: 'Claude Code', paused: false, color: '#5fa8f5', hair: '#4a3325' },
      { id: 'ren', tool: 'Codex', paused: false, color: '#5cc98a', hair: '#262a33' },
    ],
    tasks: [
      {
        id: 'server', title: 'Shop server', agent: 'misty', state: 'doing', note: '4 of 5 tests', waits: [],
        card: card({ make: 'The script that sells items', why: 'Players need somewhere to spend coins', where: 'ServerScriptService.ShopServer', uses: 'CoinService', looks: 'Script only', done: '5 of 5 tests pass', avoid: 'StarterGui, player data' }),
        runs: [{ from: 12, to: null }], doneAt: null, base: 12,
      },
      {
        id: 'window', title: 'Shop window', agent: 'kai', state: 'waiting', note: 'waits for misty', waits: ['server'],
        card: card({ make: 'A window with 10 items', why: 'Players need somewhere to spend coins', where: 'StarterGui.Shop', uses: 'BuyItem from misty', looks: 'Wood frame, paper tiles', done: 'Buying takes coins and adds the item', avoid: 'ShopServer, player data', waits: 'Shop server' }),
        runs: [{ from: 24, to: 31 }], doneAt: null, base: 24,
      },
      {
        id: 'building', title: 'Shop building', agent: 'noor', state: 'doing', note: 'placing parts', waits: [],
        card: card({ make: 'A shop players can walk into', why: 'The town has nowhere to buy things', where: 'Workspace.Town.Shop', uses: 'Nothing from the others', looks: 'Cream walls, wood floor', done: 'Doors fit a player and walls have no gaps', avoid: 'The plaza and the roads' }),
        runs: [{ from: 16, to: null }], doneAt: null, base: 16,
      },
      {
        id: 'coins', title: 'Coin pickups', agent: 'ren', state: 'review', note: 'handed in', waits: [],
        card: card({ make: 'Coins around the fountain', why: 'Players need coins to spend', where: 'Workspace.Town.Plaza', uses: 'CoinService', looks: 'Gold, spinning slowly', done: '6 of 6 tests pass', avoid: 'ShopServer, player data' }),
        runs: [{ from: 12.4, to: 32.3 }], doneAt: null, base: 12.4,
      },
      {
        id: 'lamps', title: 'Harbour lamps', agent: null, state: 'open', note: 'nobody', waits: [],
        card: card({ make: 'Lamps along the dock', why: 'The dock is too dark at night', where: 'Workspace.Town.Dock', uses: 'DayNight', looks: 'Same as the plaza lamps', done: 'Every plank is lit at midnight', avoid: 'The boats' }),
        runs: [], doneAt: null, base: 0,
      },
      {
        id: 'together', title: 'Test together', agent: null, state: 'waiting', note: 'waits for 3 tasks', waits: ['server', 'window', 'building'],
        card: card({ make: 'One playtest of the whole shop', done: 'All three parts work together' }),
        runs: [], doneAt: null, base: 0,
      },
    ],
    groups: ['Scripts', 'Screens', 'World', 'Player data'],
    parts: [
      { id: 'ShopServer', name: 'ShopServer', group: 'Scripts', count: { task: 'server', one: 'line', many: 'lines', each: 4, at: [...every(14.8, 23.8, 0.3), ...every(25, 30.8, 0.6)] } },
      { id: 'CoinPickup', name: 'CoinPickup', group: 'Scripts', count: { task: 'coins', one: 'line', many: 'lines', each: 4, at: every(22.6, 28.6, 0.4) } },
      { id: 'CoinService', name: 'CoinService', group: 'Scripts' },
      { id: 'DayNight', name: 'DayNight', group: 'Scripts' },
      { id: 'ShopWindow', name: 'Shop window', group: 'Screens', count: { task: 'window', one: 'item', many: 'items', each: 1, at: [27.4, 28, 28.6, 29.2, 29.8, 30.4, 31.3, 31.8, 32.3, 32.8] } },
      { id: 'CoinCounter', name: 'Coin counter', group: 'Screens' },
      { id: 'ShopBuilding', name: 'Shop building', group: 'World', count: { task: 'building', one: 'part', many: 'parts', each: 1, at: [...every(18.2, 23, 0.4), ...every(24.8, 32.3, 0.3), ...every(33.6, 36.3, 0.18)] } },
      { id: 'Plaza', name: 'Plaza coins', group: 'World', count: { task: 'coins', one: 'coin', many: 'coins', each: 1, at: [13.8, 14.4, 15.2, 16, 16.6, 17.4, 18, 18.6, 19.4] } },
      { id: 'Dock', name: 'Dock', group: 'World', count: { task: 'lamps', one: 'lamp', many: 'lamps', each: 1, at: every(0.9, 3.65, 0.55) } },
      { id: 'Trees', name: 'Trees', group: 'World' },
      { id: 'PlayerData', name: 'PlayerData', group: 'Player data', locked: true },
    ],
    touches: [
      { task: 'server', part: 'ShopServer', from: 12, to: null },
      { task: 'server', part: 'CoinService', from: 18.4, to: null, uses: true },
      { task: 'window', part: 'ShopServer', from: 24.2, to: null, uses: true },
      { task: 'window', part: 'ShopWindow', from: 27, to: null },
      { task: 'building', part: 'ShopBuilding', from: 16, to: null },
      { task: 'coins', part: 'Plaza', from: 12.4, to: null },
      { task: 'coins', part: 'CoinPickup', from: 22.4, to: null },
      { task: 'coins', part: 'Trees', from: 30.2, to: 32.3 },
    ],
    steps: [
      step('misty', 10, 'Not started'), step('misty', 12, 'Reading'), step('misty', 14.6, 'Writing ShopServer'), step('misty', 31, 'Testing, 4 of 5'),
      step('kai', 10, 'Not started'), step('kai', 24, 'Reading'), step('kai', 27, 'Building the window'), step('kai', 31, 'Waits for misty'),
      step('noor', 10, 'Not started'), step('noor', 16, 'Reading'), step('noor', 17.8, 'Laying the floor'), step('noor', 24.6, 'Building walls'), step('noor', 31, 'Building the counter'), step('noor', 32, 'Placing parts'),
      step('ren', 10, 'Not started'), step('ren', 12.4, 'Reading'), step('ren', 13.8, 'Placing coins'), step('ren', 20.4, 'Testing'), step('ren', 22.4, 'Writing CoinPickup'), step('ren', 28.8, 'Refused'), step('ren', 30.2, 'Cleaning up'), step('ren', 32.3, 'Handed in'),
    ],
    events: [
      event(12, 'misty', 'read the brief', 'server'),
      event(12.2, 'misty', 'took ShopServer', 'server', 'ShopServer'),
      event(12.4, 'ren', 'took the plaza', 'coins', 'Plaza'),
      event(12.9, 'ren', 'read the brief', 'coins'),
      event(13.4, 'ren', 'repeated the task back', 'coins'),
      event(13.8, 'ren', 'placed the first coin', 'coins', 'Plaza'),
      event(14.6, 'misty', 'started writing ShopServer', 'server', 'ShopServer'),
      event(16, 'noor', 'took 84 by 68 studs for the shop', 'building', 'ShopBuilding'),
      event(16.6, 'noor', 'read the brief', 'building'),
      event(17.2, 'noor', 'repeated the task back', 'building'),
      event(17.8, 'noor', 'started the floor', 'building', 'ShopBuilding'),
      event(18.4, 'misty', 'read CoinService', 'server', 'CoinService'),
      event(19.4, 'ren', 'placed the ninth coin', 'coins', 'Plaza'),
      event(20.4, 'ren', 'started 6 tests', 'coins'),
      event(21.2, 'misty', 'finished the price check', 'server', 'ShopServer'),
      event(22.2, 'ren', 'passed 6 of 6 tests', 'coins'),
      event(22.4, 'ren', 'started CoinPickup', 'coins', 'CoinPickup'),
      event(23.2, 'noor', 'finished the floor', 'building', 'ShopBuilding'),
      event(24, 'misty', 'gave kai BuyItem', 'server', 'ShopServer', 'contract', 'window'),
      event(24.3, 'kai', 'read the brief', 'window'),
      event(24.6, 'noor', 'started the walls', 'building', 'ShopBuilding'),
      event(26.2, 'kai', 'repeated the task back', 'window'),
      event(27, 'kai', 'started the shop window', 'window', 'ShopWindow'),
      event(28.8, 'ren', 'tried ShopServer, misty has it', 'coins', 'ShopServer', 'refused'),
      event(29.6, 'noor', 'put up the shelves', 'building', 'ShopBuilding'),
      event(30.2, 'ren', 'moved 2 trees nobody claimed', 'coins', 'Trees'),
      event(30.5, 'kai', 'placed 6 of 10 items', 'window', 'ShopWindow'),
      event(31, 'misty', 'added currency to BuyItem', 'server', 'ShopServer', 'contract', 'window'),
      event(31.1, 'kai', 'stopped to wait for misty', 'window'),
      event(31.6, 'misty', 'passed 4 of 5 tests', 'server'),
      event(32, 'noor', 'finished the counter', 'building', 'ShopBuilding'),
      event(32.3, 'ren', 'handed in Coin pickups', 'coins', undefined, 'handed'),
    ],
    needs: [
      {
        id: 'coins', kind: 'review', title: 'Coin pickups', brief: 'ren, handed in 14:32', text: 'ren handed it in at 14:32 and every test passed.', agent: 'ren', about: ['task:coins'],
        checks: ['A coin gives 1', 'A coin disappears once', 'Two players, one winner', 'Coins come back after 30 s', 'Coins save on leave', 'None outside the plaza'],
        choices: [{ id: 'accept', label: 'Accept', main: true }, { id: 'back', label: 'Send back', asks: true }],
      },
      {
        id: 'stuck', kind: 'stuck', title: 'misty and kai are stuck', brief: 'Since 14:31', text: 'misty needs kai’s window to run the last test. kai needs that test to pass before buying works.', agent: 'misty', about: ['task:server', 'task:window'], checks: [],
        choices: [{ id: 'misty', label: 'misty goes first', main: true }, { id: 'kai', label: 'kai goes first' }],
      },
      {
        id: 'rule', kind: 'rule', title: 'Snap shop parts to 1 stud', brief: 'A rule from noor', text: 'noor wants this as a rule for everyone.', agent: 'noor', about: ['agent:noor', 'task:building'], checks: [],
        choices: [{ id: 'yes', label: 'Make it a rule', main: true }, { id: 'no', label: 'No' }],
      },
    ],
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
        this.log(d.me, `${command.paused ? 'paused' : 'resumed'} ${command.agent}`, 'message', { to: command.agent });
        break;
      case 'pauseAll':
        for (const a of d.agents) this.pause(a.id, command.paused);
        this.log(d.me, `${command.paused ? 'paused' : 'resumed'} everyone`);
        break;
      case 'assign':
        this.assign(command.task, command.agent);
        break;
      case 'message':
        this.log(d.me, `told ${command.agent}: ${command.text}`, 'message', { to: command.agent });
        break;
      case 'handOver':
        d.boss = command.to;
        this.log(d.me, command.to === d.me ? 'took over as boss' : `made ${command.to} the boss`);
        break;
      case 'addTask': {
        const id = `task-${d.tasks.length}`;
        d.tasks.push({ id, title: command.title, agent: null, state: 'open', note: 'nobody', waits: [], card: command.card, runs: [], doneAt: null, base: 0 });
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

  private log(who: string, text: string, kind: EventKind = 'note', about: Pick<RoomEvent, 'task' | 'part' | 'to'> = {}) {
    this.data.events.push({ at: this.t, who, text, kind, ...about });
  }

  private say(agent: string | null, text: string) {
    if (agent) this.data.steps.push({ agent, at: this.t, text });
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
    this.log(this.data.me, `gave ${to} ${task.title}`, 'message', { task: task.id, to });
    this.close(task);
    task.agent = to;
    task.state = 'queued';
    task.note = 'up next';
    if (from) {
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
    this.log(id, `started ${task.title}`, 'note', { task: task.id });
  }

  private handIn(id: string, checks: string[]) {
    const task = this.task(id);
    const agent = task.agent!;
    this.say(agent, 'Handed in');
    this.set(task, 'review', 'handed in');
    this.log(agent, `handed in ${task.title}`, 'handed', { task: id });
    const time = `14:${String(Math.floor(this.t)).padStart(2, '0')}`;
    const need: Need = {
      id, kind: 'review', title: task.title, brief: `${agent}, handed in ${time}`, text: `${agent} handed it in at ${time} and every test passed.`, agent, about: [`task:${id}`], checks,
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
    if (need.kind === 'rule') this.log(d.me, choice === 'yes' ? 'made snapping to 1 stud a rule' : 'turned down the rule from noor', 'message', { to: 'noor' });
    if (need.kind === 'test') this.testTogether();
  }

  private accept(need: Need) {
    const d = this.data;
    const task = this.task(need.id);
    this.set(task, 'done', `${need.agent}, done`);
    task.doneAt = this.t;
    for (const c of d.touches) if (c.task === task.id && c.to === null) c.to = this.t;
    this.log(d.me, `accepted ${task.title}`, 'accepted', { task: task.id, to: need.agent });
    if (!taskAt(d, need.agent, this.t)) this.say(need.agent, 'Free');
    this.next(need.agent);
    const together = this.task('together');
    const left = together.waits.filter((id) => this.task(id).state !== 'done').length;
    together.note = left ? `waits for ${left} ${left === 1 ? 'task' : 'tasks'}` : 'ready';
    if (!left && together.state === 'waiting') {
      together.state = 'review';
      d.needs.push({
        id: 'together', kind: 'test', title: 'Test it together', brief: 'All three parts are in', text: 'The server, the window and the building are all accepted. One playtest runs the whole shop.', checks: [], agent: d.me, about: [],
        choices: [{ id: 'run', label: 'Start the playtest', main: true }],
      });
    }
  }

  private sendBack(need: Need, reason: string) {
    const task = this.task(need.id);
    const agent = task.agent!;
    this.log(this.data.me, `sent back ${task.title}${reason ? `: ${reason}` : ''}`, 'message', { task: task.id, to: agent });
    this.beats.set(task.id, [
      { after: 1, run: () => { this.say(agent, 'Testing'); this.log(agent, 'started testing the fixes', 'note', { task: task.id }); } },
      { after: 1, run: () => this.handIn(task.id, need.checks) },
    ]);
    for (const other of this.data.tasks) {
      if (other.agent === agent && other.state === 'doing') this.set(other, 'queued', 'up next');
    }
    this.set(task, 'doing', 'fixing it');
    this.say(agent, 'Fixing it');
    this.log(agent, 'started fixing it', 'note', { task: task.id });
  }

  private unstick(first: string) {
    const d = this.data;
    const server = this.task('server');
    const win = this.task('window');
    const tests = ['BuyItem takes the right coins', 'Not enough coins is refused', 'Amount is capped at 99', 'Currency is checked', 'The window can call it'];
    const looks = ['All 10 items show', 'Prices match the server', 'Buying takes coins', 'Buying adds the item'];
    const serverDone = (after: Minutes, then: () => void): Beat[] => [
      { after, run: () => { this.say(server.agent, 'Testing, 5 of 5'); server.note = '5 of 5 tests'; this.log(server.agent!, 'passed 5 of 5 tests', 'contract', { task: 'server', part: 'ShopServer', to: 'window' }); then(); } },
      { after: 0.5, run: () => this.handIn('server', tests) },
    ];
    const windowDone = (after: Minutes): Beat[] => [{ after, run: () => this.handIn('window', looks) }];
    const resume = () => {
      this.set(win, 'doing', 'adding items');
      this.say(win.agent, 'Adding the last 4 items');
      this.log(win.agent!, 'started the last 4 items', 'note', { task: 'window', part: 'ShopWindow' });
    };
    this.log(d.me, `told ${first} to go first`, 'message', { to: this.task(first === 'misty' ? 'server' : 'window').agent! });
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
    this.log(this.data.me, 'ran the shop with everyone in it', 'finale');
  }

  private finishBuilding(): Beat[] {
    const say = (text: string) => this.say(this.task('building').agent, text);
    const note = (text: string) => this.log(this.task('building').agent!, text, 'note', { task: 'building', part: 'ShopBuilding' });
    return [
      { after: 0.8, run: () => { say('Raising the roof'); note('started the roof'); } },
      { after: 1.2, run: () => note('set the roof beams') },
      { after: 1.2, run: () => { say('Hanging the sign'); note('put up the awning'); } },
      { after: 1, run: () => { say('Testing'); note('hung the sign'); } },
      { after: 0.6, run: () => this.handIn('building', ['A player fits the door', 'No gaps in the walls', 'Nothing on the road', 'Every part is anchored']) },
    ];
  }

  private buildLamps(): Beat[] {
    this.data.touches.push({ task: 'lamps', part: 'Dock', from: this.t, to: null }, { task: 'lamps', part: 'DayNight', from: this.t, to: null, uses: true });
    const note = (text: string) => this.log(this.task('lamps').agent!, text, 'note', { task: 'lamps', part: 'Dock' });
    note('took the dock');
    return [
      { after: 1, run: () => note('placed the first lamp') },
      { after: 2.8, run: () => note('placed the sixth lamp') },
      { after: 0.6, run: () => this.handIn('lamps', ['Every plank is lit at midnight', 'Lamps follow DayNight', 'The boats still fit']) },
    ];
  }

  private anyTask(task: Task): Beat[] {
    return [
      { after: 1, run: () => { this.say(task.agent, 'Building'); this.log(task.agent!, 'repeated the task back', 'note', { task: task.id }); } },
      { after: 3, run: () => this.handIn(task.id, [task.card.done]) },
    ];
  }
}
