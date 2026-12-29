<script lang="ts">
  import { flip } from 'svelte/animate';
  import type { Choice, Need } from '../data/types';
  import type { Session } from '../session.svelte';
  import Icon from './Icon.svelte';
  import { flipTime, leave, receiveAsk, rise, sendAsk } from './motion';

  let { session }: { session: Session } = $props();
  const need = $derived(session.need);
  const rest = $derived(session.room.needs.filter((n) => n !== need));
  let asking = $state<string | null>(null);
  let reason = $state('');
  let busy = $state(false);

  async function decide(n: Need, choice: string, why?: string) {
    if (busy) return;
    busy = true;
    await session.decide(n, choice, why);
    busy = false;
    asking = null;
    reason = '';
  }

  function press(n: Need, c: Choice) {
    if (c.asks) asking = c.id;
    else decide(n, c.id);
  }

  const focus = (node: HTMLElement) => node.focus();
</script>

<section aria-label="Needs you" in:rise|global={{ x: -40, y: 0, scale: 1, duration: 290 }} out:leave|global={{ x: -30, y: 0 }}>
  <div class="stage">
    {#if !session.isBoss}
      <h2 class="none" in:rise>Nothing to decide</h2>
    {:else if !need}
      <h2 class="none" in:rise={{ y: 30, delay: 160 }} out:leave>Nothing needs you</h2>
    {/if}
    {#each need && session.isBoss ? [need] : [] as card (card.id)}
      <article class="glass" in:rise|global={{ y: 70, scale: 0.95, duration: 300, delay: 90 }} out:leave={{ y: -46, scale: 0.94, tilt: -2.5, duration: 200 }}>
        <h2>{card.title}</h2>
        <p>{card.text}</p>
        {#if card.checks.length}
          <ul>
            {#each card.checks as t, i (t)}
              <li in:rise|global={{ x: -10, y: 0, scale: 1, delay: 170 + i * 55 }}><Icon name="check" draw delay={230 + i * 55} />{t}</li>
            {/each}
          </ul>
        {/if}
        {#if asking}
          <form in:rise={{ y: 12 }} onsubmit={(e) => { e.preventDefault(); if (reason.trim()) decide(card, asking!, reason.trim()); }}>
            <textarea class="field" rows="2" aria-label="What needs fixing" placeholder="What needs fixing?" maxlength="300" bind:value={reason} {@attach focus} onkeydown={(e) => e.key === 'Escape' && (asking = null)}></textarea>
            <div class="row">
              <button class="btn big" disabled={busy || !reason.trim()}>Send back</button>
              <button class="btn big" type="button" onclick={() => (asking = null)}>Cancel</button>
            </div>
          </form>
        {:else}
          <div class="row">
            {#each card.choices as c (c.id)}
              {#if c.main}
                <button class="btn big main" disabled={busy} in:receiveAsk|global={{ key: card.id }} out:sendAsk|global={{ key: card.id }} onclick={() => press(card, c)}>{c.label}</button>
              {:else}
                <button class="btn big" disabled={busy} onclick={() => press(card, c)}>{c.label}</button>
              {/if}
            {/each}
          </div>
        {/if}
      </article>
    {/each}
  </div>
  {#if session.isBoss && rest.length}
    <ul class="queue glass" in:rise out:leave>
      {#each rest as n (n.id)}
        <li animate:flip={{ duration: flipTime() }} in:rise={{ x: -26, y: 0, scale: 1, pop: true }} out:leave={{ y: -22 }}>
          <button onclick={() => { asking = null; session.choose(n.id); }}>
            <span class="name">{n.title}</span>
            <span class="soft">{n.brief}</span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  section { position: absolute; left: var(--edge); top: 96px; width: 372px; max-width: calc(100vw - 2 * var(--edge)); }
  .stage { display: grid; }
  .stage > * { grid-area: 1 / 1; align-self: start; }
  article { padding: 22px 22px 24px; }
  article h2 { margin-bottom: 6px; font-size: 2.625rem; line-height: 2.75rem; letter-spacing: -0.02em; }
  article p { color: #d5d8de; margin-bottom: 18px; text-wrap: pretty; }
  article ul { margin: -4px 0 20px; }
  article li { display: flex; align-items: center; gap: 10px; padding: 4px 0; }
  .row { display: flex; gap: 8px; flex-wrap: wrap; }
  form .row { margin-top: 8px; }
  .none { font-size: 2.625rem; line-height: 2.75rem; letter-spacing: -0.02em; }
  .queue { margin-top: 12px; overflow: hidden; }
  .queue button { display: block; width: 100%; padding: 13px 22px; text-align: left; transition: background-color 0.15s; }
  .queue button:focus-visible { outline-offset: -3px; border-radius: 16px; }
  .name { display: block; font: 600 1.3125rem/1.625rem var(--display); }
  .queue .soft { color: #d5d8de; }
  @media (hover: hover) and (pointer: fine) { .queue button:hover { background: rgb(255 255 255 / 0.07); } }
</style>
