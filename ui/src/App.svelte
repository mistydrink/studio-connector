<script lang="ts">
  import type { Session } from './session.svelte';
  import Details from './ui/Details.svelte';
  import Log from './ui/Log.svelte';
  import MindMap from './ui/MindMap.svelte';
  import Header from './ui/Header.svelte';
  import { leave, rise } from './ui/motion';
  import Needs from './ui/Needs.svelte';
  import Plan from './ui/Plan.svelte';
  import Timeline from './ui/Timeline.svelte';
  import Town from './ui/Town.svelte';

  let { session }: { session: Session } = $props();
  $effect(() => () => session.close());
</script>

<main>
  {#if session.map === 'town'}<Town {session} />{:else}<MindMap {session} />{/if}
  <div class={["shade", { on: session.ready && !!session.spot }]}></div>
  {#if session.ready}
    {#if session.screen === 'map'}
      <Timeline {session} />
      <div class="side">
        <Details {session} />
        <Log {session} />
      </div>
    {:else}
      <div class="boss">
        <Needs {session} />
        <Plan {session} />
      </div>
    {/if}
    <Header {session} />
  {/if}
  {#if session.failed}
    <p class="note glass" role="alert" in:rise out:leave>{session.failed}<button class="btn small" onclick={() => (session.failed = '')}>OK</button></p>
  {/if}
</main>

<style>
  main { position: relative; height: 100%; overflow: hidden; }
  .shade { position: absolute; inset: 0 0 auto; height: 110px; pointer-events: none; opacity: 0; transition: opacity 0.28s; background: linear-gradient(rgb(17 18 20 / 0.85), rgb(17 18 20 / 0)); }
  .shade.on { opacity: 1; }
  .side { position: absolute; right: var(--edge); top: 88px; bottom: 84px; width: 328px; display: flex; flex-direction: column; gap: 12px; }
  .boss { position: absolute; inset: 0; pointer-events: none; }
  .boss > :global(*) { pointer-events: auto; }
  @media (max-width: 860px) {
    .side { left: var(--edge); width: auto; top: auto; height: 210px; }
    .side > :global(aside) { max-height: none; }
    .side > :global(aside ~ *) { display: none; }
    .boss { top: 160px; padding: 0 var(--edge) 16px; overflow: auto; pointer-events: auto; }
    .boss > :global(*) { position: static; width: auto; max-width: none; max-height: none; margin-bottom: 12px; }
  }
  .note { position: absolute; z-index: 5; left: 50%; top: 50%; translate: -50% -50%; padding: 14px 18px; display: flex; gap: 14px; align-items: center; }
</style>
