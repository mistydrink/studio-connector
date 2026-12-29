<script lang="ts">
  import { flip } from 'svelte/animate';
  import type { Task } from '../data/types';
  import type { Session } from '../session.svelte';
  import Menu from './Menu.svelte';
  import { flipTime, leave, rise } from './motion';
  import TaskDialog from './TaskDialog.svelte';

  let { session }: { session: Session } = $props();
  const room = $derived(session.room);
  let adding = $state(false);

  const rows = $derived.by(() => {
    const out: { task: Task; deep: number }[] = [];
    const add = (task: Task, deep: number) => {
      if (out.some((r) => r.task === task)) return;
      out.push({ task, deep });
      for (const t of room.tasks) if (t.waits[0] === task.id && t.waits.length === 1) add(t, deep + 1);
    };
    for (const t of room.tasks) if (!t.waits.length) add(t, 0);
    for (const t of room.tasks) if (t.waits.length > 1) out.push({ task: t, deep: 0 });
    return out;
  });
  const agent = (id: string | null) => room.agents.find((a) => a.id === id);
  const note = (t: Task) => {
    if (!t.agent) return t.note[0].toUpperCase() + t.note.slice(1);
    if (agent(t.agent)?.paused && t.state === 'doing') return `${t.agent}, paused`;
    return t.note.startsWith(t.agent) ? t.note : `${t.agent}, ${t.note}`;
  };
  const people = (t: Task) =>
    room.agents.filter((a) => a.id !== t.agent).map((a) => {
      const busy = room.tasks.some((q) => q.agent === a.id && ['doing', 'waiting', 'queued'].includes(q.state));
      return { id: a.id, label: a.id, note: a.paused ? 'Paused' : busy ? 'Busy' : 'Free' };
    });
</script>

<aside class="glass" aria-label="Plan" in:rise|global={{ x: 40, y: 0, scale: 1, duration: 290 }} out:leave|global={{ x: 30, y: 0 }}>
  <h2>{room.name}</h2>
  <ul>
    {#each rows as { task, deep }, i (task.id)}
      <li style:padding-left="{deep * 24}px" animate:flip={{ duration: flipTime() }} in:rise|global={{ x: 22, y: 0, scale: 1, delay: 60 + i * 45 }}>
        {#if deep}<span class="elbow" style:left="{deep * 24 - 20}px"></span>{/if}
        <span class="what">
          <span class={["name", { done: task.state === 'done' }]}>{task.title}</span>
          <span class="state soft">
            {#key note(task)}<span in:rise={{ y: 14, scale: 1, duration: 240 }} out:leave={{ y: -14, scale: 1, duration: 140 }}>{note(task)}</span>{/key}
          </span>
        </span>
        {#if session.isBoss && task.state !== 'done' && task.id !== 'together'}
          <span class="acts">
            {#if task.agent && agent(task.agent)}
              {const paused = $derived(agent(task.agent)!.paused)}
              <button class="btn small pause" onclick={() => session.send({ do: 'pause', agent: task.agent!, paused: !paused })} aria-label="{paused ? 'Resume' : 'Pause'} {task.agent}">{paused ? 'Resume' : 'Pause'}</button>
            {/if}
            <Menu small label={task.agent ? 'Reassign' : 'Assign'} options={people(task)} choose={(to) => session.send({ do: 'assign', task: task.id, agent: to })} />
          </span>
        {/if}
      </li>
    {/each}
  </ul>
  <div class="foot">
    <button class="btn" disabled={!session.isBoss} onclick={() => (adding = true)}>Add task</button>
    <span>Next playtest: {room.playtest}</span>
  </div>
</aside>

{#if adding}<TaskDialog {session} close={() => (adding = false)} />{/if}

<style>
  aside { position: absolute; right: var(--edge); top: 96px; width: 408px; max-width: calc(100vw - 2 * var(--edge)); max-height: calc(100vh - 124px); overflow: auto; padding: 18px 20px 16px; }
  h2 { margin-bottom: 6px; font-size: 1.625rem; line-height: 1.875rem; }
  li { position: relative; display: flex; align-items: center; gap: 10px; min-height: 58px; }
  .elbow { position: absolute; top: -7px; width: 12px; height: 36px; border: solid rgb(255 255 255 / 0.4); border-width: 0 0 1.5px 1.5px; border-radius: 0 0 0 6px; }
  .what { flex: 1; min-width: 0; line-height: 1.25rem; }
  .name { font: 600 1.125rem/1.25rem var(--display); background: linear-gradient(currentColor, currentColor) 0 58% / 0 1.5px no-repeat; transition: background-size 0.28s var(--out), color 0.2s; }
  .name.done { color: var(--soft); background-size: 100% 1.5px; }
  .state { display: grid; overflow: clip; }
  .state > span { grid-area: 1 / 1; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .acts { display: flex; gap: 6px; }
  .pause { min-width: 78px; }
  .foot { display: flex; align-items: center; justify-content: space-between; gap: 8px; margin-top: 12px; }
</style>
