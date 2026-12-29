<script lang="ts">
  import { untrack } from 'svelte';
  import type { Node } from '../map/graph';
  import { MindView } from '../map/view.svelte';
  import type { Session } from '../session.svelte';
  import Face from './Face.svelte';
  import Icon from './Icon.svelte';
  import { leave, receiveAsk, rise, sendAsk } from './motion';

  let { session }: { session: Session } = $props();
  const view = untrack(() => new MindView(session));
  const onMap = $derived(session.screen === 'map');
  const people = $derived(new Map(session.room.agents.map((a) => [a.id, a])));
  let dragged = false;

  const canvas = (el: HTMLCanvasElement) => untrack(() => view.open(el));
  const stage = (el: HTMLElement) => view.engine?.attachStage(el);
  const body = (id: string) => (el: HTMLElement) => view.engine?.attach(id, el);
  const root = (el: HTMLElement) => {
    const wheel = (e: WheelEvent) => view.engine?.wheel(e);
    el.addEventListener('wheel', wheel, { passive: false });
    return () => el.removeEventListener('wheel', wheel);
  };

  function down(e: PointerEvent) {
    const id = (e.target as HTMLElement).closest<HTMLElement>('[data-node]')?.dataset.node ?? null;
    view.engine?.down(e, id);
  }
  function up() {
    dragged = view.engine?.up() ?? false;
  }
  function choose(n: Node) {
    if (!dragged && n.agent && n.kind !== 'boss') session.pick(n.agent);
  }
  function keys(e: KeyboardEvent) {
    const m = ({ ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] } as Record<string, [number, number]>)[e.key];
    if (!m) return;
    e.preventDefault();
    view.engine?.nudge(...m);
  }
</script>

<svelte:window onpointermove={(e) => view.engine?.move(e)} onpointerup={up} onpointercancel={up} onblur={() => view.engine?.leave()} />

<div class="map" role="group" aria-label="Mind map" {@attach root} onpointerdown={down} ondblclick={(e) => !(e.target as HTMLElement).closest('[data-node]') && onMap && session.reset()}>
  <canvas {@attach canvas} tabindex="0" aria-label="Branches from the boss to each agent, their tasks and the parts of the game" onkeydown={keys}></canvas>
  <div class="stage" {@attach stage}>
    {#each view.graph.nodes as n (n.id)}
      {const person = $derived(people.get(n.agent ?? ''))}
      <div class="body {n.kind}" data-node={n.kind === 'group' ? undefined : n.id} style:width="{n.w}px" style:height="{n.h}px" style:--c={n.color} {@attach body(n.id)} out:leave={{ y: 0, scale: 0.6 }}>
        {#if n.kind === 'group'}
          <h3>{n.title}</h3>
        {:else if n.kind === 'part'}
          <div class={['chip', { lit: n.lit, frozen: n.frozen, dim: session.spot && !session.spot.includes(n.agent ?? '') }]}>
            <span class="row"><span class="name">{n.title}</span>{#if n.locked}<Icon name="lock" size={14} />{:else if n.done}<Icon name="check" size={15} draw />{/if}</span>
            {#if n.note}<span class="small num">{n.note}</span>{/if}
            {#if n.fill >= 0}<span class="bar"><i style:transform="scaleX({n.fill})"></i></span>{/if}
          </div>
        {:else}
          <button class={['card', { lit: n.lit, frozen: n.frozen, done: n.done, on: n.kind === 'agent' && session.picked === n.agent, dim: session.spot && n.kind !== 'boss' && !session.spot.includes(n.agent ?? '') }]}
            disabled={!onMap || !n.agent || n.kind === 'boss'} aria-pressed={n.kind === 'agent' ? session.picked === n.agent : undefined} onclick={() => choose(n)}>
            {#if n.kind !== 'task' && person}
              {#key n.title}<span class="face" in:rise={{ pop: true, scale: 0.3, y: -10 }}><Face color={person.color} hair={person.hair} size={n.kind === 'boss' ? 48 : 46} crown={n.kind === 'boss'} busy={n.kind === 'agent' && n.lit && !n.frozen} asleep={n.frozen} /></span>{/key}
            {/if}
            <span class="text">
              <span class="name">{n.title}</span>
              <span class="small">
                {#key n.note}<span in:rise={{ y: 13, scale: 1, duration: 240 }} out:leave={{ y: -13, scale: 1, duration: 140 }}>{n.note}</span>{/key}
              </span>
            </span>
            {#if n.done}<Icon name="check" draw />{/if}
          </button>
          {#each onMap && n.need ? [n.need] : [] as need (need)}
            <button class="btn main ask" in:receiveAsk={{ key: need }} out:sendAsk={{ key: need }} onclick={() => !dragged && session.go('boss', need)}>Check it</button>
          {/each}
        {/if}
      </div>
    {/each}
  </div>
</div>

<style>
  .map { position: absolute; inset: 0; overflow: hidden; touch-action: none; cursor: grab; }
  .map:active { cursor: grabbing; }
  canvas { position: absolute; inset: 0; width: 100%; height: 100%; display: block; }
  canvas:focus-visible { outline-offset: -3px; }
  .stage { position: absolute; left: 0; top: 0; width: 0; height: 0; transform-origin: 0 0; }
  .body { position: absolute; left: 0; top: 0; will-change: transform; }
  .group { border-radius: 20px; background: rgb(255 255 255 / 0.035); box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.07); }
  h3 { padding: 9px 16px; font-size: 1.125rem; line-height: 1.375rem; color: #d5d8de; }
  .card, .chip { width: 100%; height: 100%; background: #202228; box-shadow: inset 0 0 0 1.5px rgb(255 255 255 / 0.1); transition: background-color 0.28s, box-shadow 0.28s, opacity 0.2s, filter 0.28s; }
  .card { display: flex; align-items: center; gap: 12px; padding: 0 16px; border-radius: 16px; text-align: left; }
  .card:disabled { cursor: inherit; }
  .boss .card { background: var(--ink); color: #111216; box-shadow: 0 14px 44px rgb(0 0 0 / 0.4); }
  .boss .small { color: #4a4d57; }
  .card.lit:not(.done) { box-shadow: inset 0 0 0 2px var(--c), 0 10px 34px color-mix(in srgb, var(--c) 22%, transparent); background: color-mix(in srgb, var(--c) 15%, #1c1e23); }
  .boss .card.lit { background: var(--ink); box-shadow: 0 14px 44px rgb(0 0 0 / 0.4); }
  .card.on { background: color-mix(in srgb, var(--c) 34%, #1c1e23); }
  .card.done { color: var(--soft); }
  .card.done .name { text-decoration: line-through; text-decoration-thickness: 1.5px; }
  .card.frozen, .chip.frozen { filter: saturate(0.18) brightness(0.86); }
  .dim { opacity: 0.32; }
  .face { flex: none; }
  .text { flex: 1; min-width: 0; }
  .name { display: block; font: 600 1.1875rem/1.4375rem var(--display); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .boss .name { font-size: 1.375rem; line-height: 1.5rem; }
  .small { display: grid; overflow: clip; font-size: 0.9375rem; line-height: 1.1875rem; color: #d0d3db; }
  .small > span { grid-area: 1 / 1; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .chip { position: relative; display: flex; flex-direction: column; justify-content: center; padding: 0 12px; border-radius: 11px; overflow: hidden; color: #b9bdc8; }
  .chip .name { flex: 1; font: 600 1rem/1.25rem var(--body); }
  .chip .small { font-size: 0.8125rem; line-height: 1rem; }
  .chip.lit { color: #fff; box-shadow: inset 0 0 0 1.5px var(--c); background: color-mix(in srgb, var(--c) 14%, #1c1e23); }
  .row { display: flex; align-items: center; gap: 6px; }
  .bar { position: absolute; inset: auto 0 0; height: 4px; background: rgb(255 255 255 / 0.08); }
  .bar i { display: block; height: 100%; background: var(--c); transform-origin: 0 50%; transition: transform 0.28s var(--pop); }
  .ask { position: absolute; right: 12px; bottom: -20px; height: 36px; padding: 0 16px; box-shadow: 0 0 0 5px var(--bg), 0 8px 30px rgb(255 140 194 / 0.35); }
  @media (hover: hover) and (pointer: fine) { .card:hover:not(:disabled, .lit) { background: #2b2e36; } .card.lit:not(.on):hover:not(:disabled, .done) { background: color-mix(in srgb, var(--c) 25%, #1c1e23); } }
</style>
