<script lang="ts">
  import { tick } from 'svelte';
  import { leave, rise } from './motion';

  interface Option { id: string; label: string; note?: string }
  let { label, options, choose, small = false, disabled = false }: {
    label: string; options: Option[]; choose: (id: string) => void; small?: boolean; disabled?: boolean;
  } = $props();

  let open = $state(false);
  let up = $state(false);
  let place = $state({ right: 0, y: 0 });
  let trigger: HTMLButtonElement;
  let list = $state<HTMLElement>();
  const items = () => [...(list?.querySelectorAll<HTMLButtonElement>('button') ?? [])];

  async function show() {
    const r = trigger.getBoundingClientRect();
    up = r.bottom + options.length * 52 + 24 > innerHeight;
    place = { right: innerWidth - r.right, y: up ? innerHeight - r.top + 8 : r.bottom + 8 };
    open = true;
    await tick();
    items()[0]?.focus();
  }

  function hide(back = true) {
    open = false;
    if (back) trigger.focus();
  }

  function keys(e: KeyboardEvent) {
    const all = items();
    const i = all.indexOf(document.activeElement as HTMLButtonElement);
    const to = { ArrowDown: (i + 1) % all.length, ArrowUp: (i - 1 + all.length) % all.length, Home: 0, End: all.length - 1 }[e.key];
    if (to !== undefined) all[to].focus();
    else if (e.key === 'Escape') hide();
    else if (e.key === 'Tab') return hide(false);
    else return;
    e.preventDefault();
    e.stopPropagation();
  }

  function onto(node: HTMLElement) {
    document.body.append(node);
    return () => node.remove();
  }
</script>

<svelte:window onpointerdown={(e) => open && !list?.contains(e.target as Node) && !trigger.contains(e.target as Node) && hide(false)} onresize={() => (open = false)} />

<button bind:this={trigger} class={["btn", { small }]} {disabled} aria-haspopup="menu" aria-expanded={open} onclick={() => (open ? hide() : show())}>{label}</button>

{#if open}
  <div {@attach onto} class={["menu glass", { up }]} role="menu" tabindex="-1" bind:this={list} onkeydown={keys}
    style:right="{place.right}px" style:top={up ? 'auto' : `${place.y}px`} style:bottom={up ? `${place.y}px` : 'auto'}
    in:rise={{ y: up ? 8 : -8, scale: 0.95, duration: 200 }} out:leave={{ y: 0, duration: 120 }}>
    {#each options as o, i (o.id)}
      <button role="menuitem" tabindex="-1" in:rise|global={{ y: up ? 8 : -8, delay: 25 + i * 30, duration: 200 }} onclick={() => { hide(); choose(o.id); }}>
        <span>{o.label}</span>
        {#if o.note}<span class="soft">{o.note}</span>{/if}
      </button>
    {/each}
  </div>
{/if}

<style>
  .menu { position: fixed; z-index: 30; min-width: 210px; padding: 6px; background: rgb(28 29 35 / 0.94); transform-origin: top right; }
  .menu.up { transform-origin: bottom right; }
  .menu button { width: 100%; min-height: 44px; padding: 0 12px; border-radius: 10px; display: flex; align-items: center; justify-content: space-between; gap: 20px; font-weight: 600; text-align: left; transition: background-color 0.12s; }
  .menu button span:last-child:not(:first-child) { font-weight: 400; }
  .menu button:focus { background: var(--raise); }
  @media (hover: hover) and (pointer: fine) { .menu button:hover { background: var(--raise); } }
</style>
