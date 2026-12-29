<script lang="ts">
  import type { Session } from '../session.svelte';
  import Menu from './Menu.svelte';
  import { leave, rise } from './motion';
  import Roll from './Roll.svelte';
  import Settings from './Settings.svelte';

  let { session }: { session: Session } = $props();
  const room = $derived(session.room);
  const count = $derived(room.needs.length);
  let copied = $state(false);
  let timer: ReturnType<typeof setTimeout>;

  async function copy() {
    try {
      await navigator.clipboard.writeText(room.code);
      copied = true;
      clearTimeout(timer);
      timer = setTimeout(() => (copied = false), 1400);
    } catch {
      session.failed = `Copying is blocked. The code is ${room.code}`;
    }
  }
</script>

<header>
  <div class="title">
    {#if session.screen === 'map'}
      <h1 in:rise|global={{ y: 26, scale: 1, duration: 290 }} out:leave={{ y: -20, scale: 1 }}>{room.name}</h1>
    {:else}
      <h1 class="count" in:rise={{ y: 26, scale: 1, duration: 290 }} out:leave={{ y: -20, scale: 1 }}>
        {#if !session.isBoss}{room.boss} is the boss{:else if count}<Roll text={String(count)} down />{count === 1 ? ' thing needs you' : ' things need you'}{/if}
      </h1>
    {/if}
  </div>
  <nav aria-label="Screens" class={{ boss: session.screen === 'boss' }} in:rise|global={{ y: -14, delay: 60 }}>
    <span class="pill"></span>
    <button aria-current={session.screen === 'map' ? 'page' : undefined} onclick={() => session.go('map')}>Map</button>
    <button aria-current={session.screen === 'boss' ? 'page' : undefined} onclick={() => session.go('boss')}>Boss</button>
  </nav>
  <div class="tools" in:rise|global={{ y: -14, delay: 120 }}>
    {#if session.screen === 'map'}
      <button class="btn copy" in:rise={{ y: 0 }} onclick={copy}>
        {#key copied}<span in:rise={{ y: 14, scale: 1, duration: 220 }}>{copied ? 'Copied' : 'Copy room code'}</span>{/key}
      </button>
    {:else}
      <button class="btn" in:rise={{ y: 0 }} disabled={!session.isBoss} onclick={() => session.send({ do: 'pauseAll', paused: !session.allPaused })}>{session.allPaused ? 'Resume everyone' : 'Pause everyone'}</button>
      {#if session.isBoss}
        <Menu label="Hand over" options={room.agents.filter((a) => a.id !== room.me).map((a) => ({ id: a.id, label: a.id }))} choose={(to) => session.send({ do: 'handOver', to })} />
      {:else}
        <button class="btn" in:rise={{ y: 0 }} onclick={() => session.send({ do: 'handOver', to: room.me })}>Take over</button>
      {/if}
    {/if}
    <Settings {session} />
  </div>
</header>

<style>
  header { position: absolute; z-index: 3; inset: 24px var(--edge) auto; display: flex; align-items: flex-start; gap: 10px; pointer-events: none; }
  header :global(:is(button, nav)) { pointer-events: auto; }
  .title { display: grid; flex: 1; min-width: 0; }
  h1 { grid-area: 1 / 1; font-size: clamp(1.75rem, 3.3vw, 2.875rem); line-height: 1.06; letter-spacing: -0.02em; }
  .count { font-size: 1.5rem; line-height: 40px; letter-spacing: -0.01em; white-space: nowrap; }
  nav { position: relative; display: grid; grid-template-columns: 72px 72px; }
  nav button { position: relative; height: 40px; font-weight: 600; color: #c3c7d0; transition: color 0.18s; border-radius: 9px; }
  nav button[aria-current] { color: #fff; }
  .pill { position: absolute; left: 0; top: 0; width: 72px; height: 40px; border-radius: 9px; background: var(--raise); transition: transform 0.28s var(--out); }
  .boss .pill { transform: translateX(72px); }
  .tools { display: flex; gap: 10px; }
  .copy { min-width: 150px; }
  @media (max-width: 860px) {
    header { flex-wrap: wrap; top: 14px; }
    .title { flex-basis: 100%; }
    .tools { margin-left: auto; }
    .copy { min-width: 0; }
  }
</style>
