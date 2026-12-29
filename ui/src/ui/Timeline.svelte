<script lang="ts">
  import type { Session } from '../session.svelte';
  import Icon from './Icon.svelte';
  import { leave, rise } from './motion';
  import Roll from './Roll.svelte';

  let { session }: { session: Session } = $props();
  const room = $derived(session.room);
  const start = $derived(room.start);
  const end = $derived(36 + Math.max(0, Math.ceil((session.now - 35) / 5)) * 5);
  const now = $derived(session.now);
  const x = (m: number) => ((m - start) / (end - start)) * 100;

  let hot = $state(false);
  const lastEvent = $derived(session.said);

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
    <p class="said">
      <span class="clock soft"><Roll text={session.clock} /></span>
      <span class="line" aria-live="polite">
        {#key lastEvent}
          <span in:rise={{ y: 26, scale: 1, duration: 280 }} out:leave={{ y: -26, scale: 1, duration: 160 }}>{lastEvent ? `${lastEvent.who} ${lastEvent.text}` : 'Nobody has started'}</span>
        {/key}
      </span>
    </p>
    <span class="steps">
      {#if !session.live}<button class="btn" in:rise={{ x: 14, y: 0 }} out:leave={{ x: 14, y: 0 }} onclick={() => session.goLive()}>Live</button>{/if}
      <button class="btn icon" aria-label="Earlier" onclick={() => session.jump(-1)}><Icon name="left" /></button>
      <button class="btn icon" aria-label="Later" disabled={session.live} onclick={() => session.jump(1)}><Icon name="right" /></button>
    </span>
  </div>
  <div class={["tracks", { hot }]}>
    {#each room.agents as agent, row (agent.id)}
      <div class="row">
        <span class="who">{agent.id}</span>
        <div class="lane">
          {#each room.spans.filter((s) => s.agent === agent.id) as s, i (`${s.agent}${s.from}`)}
            {const to = $derived(Math.min(s.to ?? now, now))}
            <span class={["span", s.kind, { open: s.to === null }]} style:left="{x(s.from)}%" style:width="calc({Math.max(0.2, x(to) - x(s.from))}% - 3px)" style:--i={row * 1.4 + i}>{s.text}</span>
          {/each}
        </div>
      </div>
    {/each}
    <div class="over">
      <div class="veil" style:transform="scaleX({1 - x(session.at) / 100})"></div>
      <div class="head" style:transform="translateX({x(session.at)}%)"><i></i></div>
      <input type="range" aria-label="Time" aria-valuetext={session.clock} min={start} max={end} step="0.05" value={session.at}
        oninput={(e) => { session.scrub(Number(e.currentTarget.value)); e.currentTarget.value = String(session.at); }}
        onpointerdown={() => (hot = true)} onpointerup={() => (hot = false)} onpointercancel={() => (hot = false)} />
    </div>
  </div>
</section>

<style>
  section { position: absolute; inset: auto 0 0; padding: 26px var(--edge) 22px; background: linear-gradient(to bottom, rgb(17 18 20 / 0), rgb(17 18 20 / 0.94) 34%); pointer-events: none; }
  section :is(button, input) { pointer-events: auto; }
  .top { display: flex; align-items: center; gap: 14px; height: 44px; }
  .play { position: relative; flex: none; width: 44px; height: 44px; border-radius: 99px; background: var(--ink); transition: transform 0.15s var(--out); }
  .play:active { transform: scale(0.92); }
  .bar { position: absolute; top: 14px; left: 16.5px; width: 7.5px; height: 16px; background: #111216; transition: clip-path 0.24s var(--out), transform 0.24s var(--out); }
  .a { clip-path: polygon(0 0, 100% 25%, 100% 75%, 0 100%); }
  .b { left: 23.9px; clip-path: polygon(0 25%, 100% 50%, 100% 50%, 0 75%); }
  .playing .a { clip-path: polygon(0 0, 62% 0, 62% 100%, 0 100%); transform: translateX(-1px); }
  .playing .b { clip-path: polygon(0 0, 62% 0, 62% 100%, 0 100%); transform: translateX(0.5px); }
  .said { display: flex; flex: 1; min-width: 0; gap: 12px; font: 500 1.5rem/1.875rem var(--display); }
  .clock { flex: none; }
  .line { display: grid; min-width: 0; flex: 1; overflow: clip; }
  .line > span { grid-area: 1 / 1; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .steps { display: flex; gap: 6px; }
  .tracks { position: relative; margin-top: 14px; padding-left: 64px; }
  .row { display: flex; height: 24px; margin-bottom: 5px; }
  .who { width: 64px; margin-left: -64px; line-height: 24px; font-weight: 600; }
  .lane { position: relative; flex: 1; }
  .span { position: absolute; top: 0; height: 24px; padding: 0 8px; border-radius: 6px; font-size: 0.875rem; line-height: 24px; white-space: nowrap; overflow: hidden; background: rgb(255 255 255 / 0.17); transform-origin: 0 50%; animation: wipe 0.5s var(--out) backwards; animation-delay: calc(var(--i) * 55ms); }
  .read { background: rgb(255 255 255 / 0.08); }
  .test { background: repeating-linear-gradient(115deg, rgb(255 255 255 / 0.24) 0 5px, rgb(255 255 255 / 0.09) 5px 10px); }
  .test.open::before { content: ''; position: absolute; inset: 0 -20px; background: repeating-linear-gradient(115deg, rgb(255 255 255 / 0.12) 0 5px, transparent 5px 10px); animation: slide 0.7s linear infinite; }
  .wait { background: none; box-shadow: inset 0 0 0 1.5px rgb(255 255 255 / 0.55); }
  .refused { background: var(--ink); color: #111216; }
  .over { position: absolute; inset: 0 0 0 64px; }
  .veil { position: absolute; inset: 0; background: rgb(17 18 20 / 0.72); transform-origin: 100% 50%; }
  .head { position: absolute; inset: -6px 0 -2px; pointer-events: none; }
  .head i { position: absolute; left: -1px; top: 0; bottom: 0; width: 2px; border-radius: 2px; background: #fff; transition: transform 0.18s var(--pop); }
  .hot .head i { transform: scaleX(2) scaleY(1.08); }
  input { position: absolute; inset: -6px 0; width: 100%; height: calc(100% + 12px); margin: 0; opacity: 0; cursor: ew-resize; }
  .over:has(input:focus-visible) { outline: 2px solid #fff; outline-offset: 5px; border-radius: 4px; }
  @keyframes wipe { from { transform: scaleX(0); opacity: 0; } }
  @keyframes slide { to { transform: translateX(11px); } }
  @media (max-width: 700px) { .said { font-size: 1.125rem; line-height: 1.5rem; } .steps .icon { display: none; } }
</style>
