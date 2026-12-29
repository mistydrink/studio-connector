<script lang="ts">
  import { stepAt, taskAt } from '../data/clock';
  import type { Session } from '../session.svelte';
  import Icon from './Icon.svelte';
  import { leave, rise } from './motion';

  let { session }: { session: Session } = $props();
  const agent = $derived(session.room.agents.find((a) => a.id === session.picked));
  const task = $derived(agent && taskAt(session.room, agent.id, session.at));
  const rows = $derived(
    task ? [['Make', task.card.make], ['Done when', task.card.done], ['Uses', task.card.uses], ['Don’t touch', task.card.avoid]].filter((r) => r[1]) : [],
  );
  let text = $state('');
  let sending = $state(false);

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!agent || !text.trim()) return;
    const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
    sending = true;
    if (await session.tell(agent.id, text.trim(), [box.left + box.width / 2, box.top])) text = '';
    sending = false;
  }
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && session.picked && session.pick(null)} />

{#if agent}
  {#key agent.id}
    <aside class="glass" aria-label={agent.id} in:rise={{ x: 34, y: 0, scale: 0.97, duration: 290 }} out:leave={{ x: 22, y: 0 }}>
      <div class="top">
        <span class="soft">{agent.id}, {agent.tool}</span>
        <button class="btn icon" aria-label="Close" onclick={() => session.pick(null)}><Icon name="close" /></button>
      </div>
      <h2>{task?.title ?? (stepAt(session.room, agent.id, session.at) || 'Free')}</h2>
      <dl>
        {#each rows as [k, v], i (k)}
          <div in:rise|global={{ delay: 60 + i * 45, y: 12 }}><dt class="soft">{k}</dt><dd>{v}</dd></div>
        {/each}
      </dl>
      <form onsubmit={submit}>
        <input class="field" aria-label="Message {agent.id}" placeholder="Message {agent.id}" maxlength="240" bind:value={text} />
        <button class="btn" disabled={sending || !text.trim()}>Send</button>
      </form>
    </aside>
  {/key}
{/if}

<style>
  aside { position: absolute; right: var(--edge); top: 88px; width: min(340px, calc(100vw - 2 * var(--edge))); max-height: calc(100vh - 330px); overflow: auto; padding: 18px 20px 20px; }
  .top { display: flex; align-items: center; justify-content: space-between; }
  .top .btn { margin: -6px -8px -6px 0; background: none; }
  h2 { margin: 2px 0 8px; font-size: 1.875rem; line-height: 2.125rem; }
  dl { margin-bottom: 12px; }
  dl div { display: grid; grid-template-columns: 96px 1fr; gap: 8px; padding: 7px 0; }
  form { display: flex; gap: 8px; }
  form .btn { height: 42px; }
</style>
