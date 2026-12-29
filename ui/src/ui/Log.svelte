<script lang="ts">
  import { flip } from 'svelte/animate';
  import { clockText } from '../data/clock';
  import type { Session } from '../session.svelte';
  import { flipTime, leave, rise } from './motion';

  let { session }: { session: Session } = $props();
  const colors = $derived(new Map(session.room.agents.map((a) => [a.id, a.color])));
  const list = $derived(
    session.room.events.map((e, i) => ({ e, i })).filter(({ e }) => !session.picked || e.who === session.picked || e.to === session.picked).reverse(),
  );
  const current = $derived(session.live ? -1 : (list.find(({ e }) => e.at <= session.at)?.i ?? -1));
  let box = $state<HTMLElement>();

  $effect(() => {
    const row = current >= 0 ? box?.querySelector<HTMLElement>(`[data-i="${current}"]`) : null;
    if (!box) return;
    box.scrollTo({ top: row ? row.offsetTop - box.clientHeight / 3 : 0, behavior: session.calm ? 'auto' : 'smooth' });
  });
</script>

<section class="glass" aria-label="Log" in:rise|global={{ x: 40, y: 0, scale: 1 }} out:leave|global={{ x: 30, y: 0 }}>
  <div class="head">
    <h2>{session.picked ? `${session.picked}’s log` : 'Log'}</h2>
    <span class="soft num">{list.length}</span>
  </div>
  <ol bind:this={box}>
    {#each list as { e, i }, row (i)}
      <li data-i={i} animate:flip={{ duration: flipTime() }} in:rise|global={{ x: 26, y: 0, scale: 1, delay: Math.min(row, 12) * 28 }}>
        <button class={{ now: i === current, later: e.at > session.at, refused: e.kind === 'refused' }} style:--c={colors.get(e.who)} onclick={() => session.revisit(e)}>
          <span class="soft num">{clockText(e.at)}</span>
          <span><b>{e.who}</b> {e.text}</span>
        </button>
      </li>
    {/each}
  </ol>
</section>

<style>
  section { flex: 1; min-height: 0; display: flex; flex-direction: column; overflow: hidden; }
  .head { display: flex; align-items: baseline; justify-content: space-between; padding: 14px 18px 8px; }
  h2 { font-size: 1.5rem; line-height: 1.75rem; }
  ol { position: relative; flex: 1; min-height: 0; margin: 0; padding: 0 8px 10px; list-style: none; overflow: hidden auto; scrollbar-width: thin; scrollbar-color: rgb(255 255 255 / 0.2) transparent; }
  button { width: 100%; display: grid; grid-template-columns: 44px 1fr; gap: 8px; padding: 7px 10px; border-radius: 9px; text-align: left; line-height: 1.25rem; overflow-wrap: anywhere; transition: background-color 0.15s, opacity 0.2s; }
  button:focus-visible { outline-offset: -2px; }
  b { font-weight: 600; color: var(--c); }
  .now { background: var(--raise); }
  .later { opacity: 0.35; }
  .refused { box-shadow: inset 0 0 0 1.5px rgb(255 255 255 / 0.45); }
  @media (hover: hover) and (pointer: fine) { button:hover { background: rgb(255 255 255 / 0.08); } }
</style>
