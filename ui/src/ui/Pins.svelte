<script lang="ts">
  import { localTime, stepAt } from '../data/clock';
  import { SHOP } from '../data/places';
  import type { Session } from '../session.svelte';
  import type { TownView } from '../world/view.svelte';
  import Icon from './Icon.svelte';
  import { leave, receiveAsk, rise, sendAsk } from './motion';
  import { pin } from './pin';

  let { session, view }: { session: Session; view: TownView } = $props();

  const HIGH: Record<string, number> = { noor: 84, ren: 40, misty: 30, kai: 24 };
  const room = $derived(session.room);
  const onMap = $derived(session.screen === 'map');
  const shop = $derived(room.tasks.find((t) => t.id === SHOP.task));
  const shopTime = $derived(shop ? localTime(shop, session.at) : -1);
  const windowOpen = $derived(onMap && shopTime >= SHOP.from);
  const placed = $derived(SHOP.items.filter((i) => i.at <= shopTime).length);
  const asks = $derived(new Map(session.live && session.isBoss ? room.needs.filter((n) => n.kind === 'review').map((n) => [n.agent, n.id]) : []));

  const status = (id: string) => (session.live && room.agents.find((a) => a.id === id)?.paused ? 'Paused' : stepAt(room, id, session.at));
  const shown = $derived(
    room.agents.filter((a) => onMap || session.spot?.includes(a.id)),
  );
</script>

{#snippet name(id: string)}
  <button class={["name", { on: session.picked === id }]} disabled={!onMap} onclick={() => session.pick(id)}>
    <span class="who">{id}</span>
    <span class="doing">
      {#key status(id)}
        <span in:rise={{ y: 12, scale: 1, duration: 240 }} out:leave={{ y: -12, scale: 1, duration: 140 }}>{status(id)}</span>
      {/key}
    </span>
  </button>
{/snippet}

<div class="pins">
  {#each view.scene.slabs as slab (slab.name)}
    <div class="pin" {@attach pin(view.world, () => slab.spot, true)}>
      <span class={["slab", { dark: slab.name === 'ShopServer' }]}>{slab.name}{#if slab.locked}<Icon name="lock" size={14} />{/if}</span>
    </div>
  {/each}

  {#each shown as agent, i (agent.id)}
    {const kai = $derived(agent.id === 'kai' && windowOpen)}
    <div class={["pin", { front: session.picked === agent.id || asks.has(agent.id) }]} {@attach pin(view.world, () => view.world!.headOf(agent.id), false, kai ? 124 : 57)}>
      <div class={["flag", { kai }]} style:--high="{HIGH[agent.id] ?? 36}px" in:rise|global={{ delay: 70 * i, y: 22, pop: true, scale: 0.8 }} out:leave={{ duration: 130 }}>
        <span class="stem"></span>
        <div class="tag">
          {@render name(agent.id)}
          {#each onMap && asks.has(agent.id) ? [asks.get(agent.id)!] : [] as need (need)}
            <button class="btn main ask" in:receiveAsk={{ key: need }} out:sendAsk={{ key: need }} onclick={() => session.go('boss', need)}>Check it</button>
          {/each}
        </div>
        {#if kai}
          <div class="window" in:rise={{ pop: true, scale: 0.7, y: 16 }} out:leave>
            {#each SHOP.items as item, n (item.name)}
              <span class="cell">
                {#if n < placed}
                  <span class="item num" in:rise={{ pop: true, scale: 0.3, y: -18, tilt: n % 2 ? 14 : -14, duration: 290 }} out:leave={{ duration: 90, y: 0 }}>
                    <Icon name={item.name} size={21} />{item.price}
                  </span>
                {/if}
              </span>
            {/each}
          </div>
        {/if}
      </div>
    </div>
  {/each}
</div>

<style>
  .pins { isolation: isolate; position: absolute; inset: 0; overflow: hidden; pointer-events: none; }
  .pin { position: absolute; left: 0; top: 0; will-change: transform; }
  .pin.front { z-index: 2; }
  .flag { --stem: max(12px, min(var(--high), var(--room, 999px))); position: absolute; left: 0; bottom: 0; transform-origin: 0 100%; }
  .stem { position: absolute; left: 0; bottom: 0; width: 1px; height: var(--stem); background: rgb(255 255 255 / 0.75); }
  .tag { position: absolute; left: 0; bottom: var(--stem); display: flex; gap: 8px; align-items: stretch; }
  .name { pointer-events: auto; text-align: left; white-space: nowrap; padding: 6px 12px 7px; border-radius: 9px 9px 9px 0; background: rgb(17 18 23 / 0.74); backdrop-filter: blur(14px); color: #fff; transition: transform 0.15s var(--out), background-color 0.15s; }
  .name:active:not(:disabled) { transform: scale(0.97); }
  .name:disabled { cursor: default; }
  .name.on { background: rgb(52 54 63 / 0.92); }
  .who { display: block; font: 600 1.375rem/1.5625rem var(--display); }
  .doing { display: grid; font-size: 0.9375rem; line-height: 1.1875rem; color: #e3e5ea; overflow: clip; }
  .doing > span { grid-area: 1 / 1; }
  .ask { pointer-events: auto; height: auto; min-height: 57px; padding: 0 22px; font-size: 1.0625rem; box-shadow: 0 10px 34px rgb(255 140 194 / 0.28); }
  .window { position: absolute; bottom: var(--stem); left: -118px; width: 236px; padding: 8px; display: grid; grid-template-columns: repeat(5, 1fr); gap: 5px; background: #f7e8c9; border-radius: 10px; box-shadow: 0 0 0 3px #7b4a2b, 0 14px 34px rgb(0 0 0 / 0.5); color: #432715; }
  .kai .tag { transform: translateX(calc(-100% - 134px)); }
  .kai .name { text-align: right; border-radius: 9px; }
  .cell { height: 44px; border-radius: 6px; background: #e4cb9d; position: relative; }
  .item { position: absolute; inset: 0; border-radius: 6px; background: #fffaf0; display: flex; flex-direction: column; align-items: center; justify-content: center; font-size: 0.75rem; line-height: 0.8125rem; font-weight: 600; }
  .slab { position: absolute; display: flex; align-items: center; gap: 5px; white-space: nowrap; font-weight: 600; font-size: 0.8rem; color: #c9cdd6; transform: translate(-50%, -50%) rotate(var(--turn, 0rad)) scale(var(--size, 1)); }
  .slab.dark { color: #111216; }
  @media (max-height: 760px), (max-width: 1000px) { .flag { zoom: 0.82; } }
  @media (max-width: 700px) { .window { display: none; } .kai .tag { transform: none; } .kai .name { text-align: left; } }
  @media (hover: hover) and (pointer: fine) { .name:hover:not(:disabled) { background: rgb(44 46 54 / 0.92); } }
</style>
