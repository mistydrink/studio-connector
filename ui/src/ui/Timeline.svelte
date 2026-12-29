<script lang="ts">
  import type { Session } from '../session.svelte';
  import Icon from './Icon.svelte';
  import { leave, rise } from './motion';
  import Roll from './Roll.svelte';

  let { session }: { session: Session } = $props();
  const room = $derived(session.room);
  const start = $derived(room.start);
  const end = $derived(36 + Math.max(0, Math.ceil((session.now - 35) / 5)) * 5);
  const colors = $derived(new Map(room.agents.map((a) => [a.id, a.color])));
  const x = (m: number) => ((m - start) / (end - start)) * 100;

  let hot = $state(false);

  function keys(e: KeyboardEvent) {
    const on = e.target as HTMLElement;
    if (e.code !== 'Space' || on.closest('button,input:not([type=range]),textarea,[role=menu],dialog')) return;
    e.preventDefault();
    session.toggle();
  }
</script>

<svelte:window onkeydown={keys} />

<section aria-label="Replay" in:rise|global={{ y: 90, scale: 1, duration: 300 }} out:leave|global={{ y: 90, scale: 1, duration: 200 }}>
  <div class="top">
    <button class={["play", { playing: session.playing }]} aria-label={session.playing ? 'Pause' : session.live ? 'Replay' : 'Play'} onclick={() => session.toggle()}>
      <span class="bar a"></span><span class="bar b"></span>
    </button>
    <span class="clock"><Roll text={session.clock} /></span>
    <span class="steps">
      {#if !session.live}<button class="btn" in:rise={{ x: 14, y: 0 }} out:leave={{ x: 14, y: 0 }} onclick={() => session.goLive()}>Live</button>{/if}
      <button class="btn icon" aria-label="Earlier" onclick={() => session.jump(-1)}><Icon name="left" /></button>
      <button class="btn icon" aria-label="Later" disabled={session.live} onclick={() => session.jump(1)}><Icon name="right" /></button>
    </span>
  </div>
  <div class={["track", { hot }]}>
    <div class="line"><i style:transform="scaleX({x(session.at) / 100})"></i></div>
    {#each room.events as e, i (i)}
      <span class={["tick", e.kind, { later: e.at > session.at }]} style:left="{x(e.at)}%" style:--c={colors.get(e.who)} in:rise={{ pop: true, scale: 0, y: 0, delay: Math.min(i, 40) * 12 }}></span>
    {/each}
    <div class="head" style:transform="translateX({x(session.at)}%)"><i></i></div>
    <input type="range" aria-label="Time" aria-valuetext={session.clock} min={start} max={end} step="0.05" value={session.at}
      oninput={(e) => { session.scrub(Number(e.currentTarget.value)); e.currentTarget.value = String(session.at); }}
      onpointerdown={() => (hot = true)} onpointerup={() => (hot = false)} onpointercancel={() => (hot = false)} />
  </div>
</section>

<style>
  section { position: absolute; z-index: 2; inset: auto var(--edge) 20px; display: flex; align-items: center; gap: 18px; pointer-events: none; }
  section :global(:is(button, input)) { pointer-events: auto; }
  .top { display: contents; }
  .play { position: relative; flex: none; width: 44px; height: 44px; border-radius: 99px; background: var(--ink); transition: transform 0.15s var(--out); }
  .play:active { transform: scale(0.92); }
  .bar { position: absolute; top: 14px; left: 16.5px; width: 7.5px; height: 16px; background: #111216; transition: clip-path 0.24s var(--out), transform 0.24s var(--out); }
  .a { clip-path: polygon(0 0, 100% 25%, 100% 75%, 0 100%); }
  .b { left: 23.9px; clip-path: polygon(0 25%, 100% 50%, 100% 50%, 0 75%); }
  .playing .a { clip-path: polygon(0 0, 62% 0, 62% 100%, 0 100%); transform: translateX(-1px); }
  .playing .b { clip-path: polygon(0 0, 62% 0, 62% 100%, 0 100%); transform: translateX(0.5px); }
  .clock { flex: none; font: 500 1.5rem/1.875rem var(--display); }
  .steps { order: 3; display: flex; gap: 6px; }
  .track { position: relative; flex: 1; height: 44px; }
  .line { position: absolute; inset: 20px 0 auto; height: 4px; border-radius: 4px; background: #34363e; overflow: hidden; }
  .line i { display: block; height: 100%; background: #8b909c; transform-origin: 0 50%; }
  .tick { position: absolute; top: 16px; width: 12px; height: 12px; margin-left: -6px; border-radius: 4px; background: var(--c); box-shadow: 0 0 0 3px var(--bg); transition: opacity 0.2s; }
  .tick.refused { background: var(--bg); box-shadow: 0 0 0 3px var(--bg), inset 0 0 0 3px var(--ink); }
  .tick.handed { top: 12px; height: 20px; }
  .tick.later { opacity: 0.35; }
  .head { position: absolute; inset: 0; pointer-events: none; }
  .head i { position: absolute; left: -1.5px; top: 4px; bottom: 4px; width: 3px; border-radius: 3px; background: #fff; box-shadow: 0 0 0 3px var(--bg); transition: transform 0.18s var(--pop); }
  .hot .head i { transform: scaleX(1.7) scaleY(1.15); }
  input { position: absolute; inset: 0; width: 100%; height: 100%; margin: 0; opacity: 0; cursor: ew-resize; }
  .track:has(input:focus-visible) { outline: 2px solid #fff; outline-offset: 5px; border-radius: 4px; }
  @media (max-width: 700px) { .steps :global(.icon) { display: none; } }
</style>
