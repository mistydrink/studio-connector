<script lang="ts">
  import type { Card } from '../data/types';
  import type { Session } from '../session.svelte';
  import Icon from './Icon.svelte';

  let { session, close }: { session: Session; close: () => void } = $props();
  const FIELDS: [keyof Card, string][] = [
    ['make', 'Make'], ['why', 'Why'], ['where', 'Where'], ['uses', 'Uses'], ['looks', 'Looks like'], ['done', 'Done when'], ['avoid', 'Don’t touch'], ['waits', 'Waits for'],
  ];
  let title = $state('');
  let card = $state<Card>({ make: '', why: '', where: '', uses: '', looks: '', done: '', avoid: '', waits: '' });
  let busy = $state(false);
  let box: HTMLDialogElement;
  const full = $derived(!!title.trim() && FIELDS.every(([k]) => card[k].trim()));

  const open = (node: HTMLDialogElement) => {
    node.showModal();
  };

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!full || busy) return;
    busy = true;
    const ok = await session.send({ do: 'addTask', title: title.trim(), card: $state.snapshot(card) });
    busy = false;
    if (ok) box.close();
  }
</script>

<dialog bind:this={box} {@attach open} class="glass" aria-labelledby="new-task" onclose={close} onclick={(e) => e.target === box && box.close()}>
  <form onsubmit={submit}>
    <div class="top"><h2 id="new-task">New task</h2><button type="button" class="btn icon" aria-label="Close" onclick={() => box.close()}><Icon name="close" /></button></div>
    <label class="wide"><span class="soft">Name</span><input class="field" maxlength="60" bind:value={title} /></label>
    <div class="grid">
      {#each FIELDS as [key, label] (key)}
        <label><span class="soft">{label}</span><input class="field" maxlength="200" bind:value={card[key]} /></label>
      {/each}
    </div>
    <div class="foot"><button class="btn big" disabled={!full || busy}>Add task</button></div>
  </form>
</dialog>

<style>
  dialog { width: min(640px, calc(100vw - 32px)); max-height: calc(100vh - 32px); border: 0; padding: 0; color: inherit; background: rgb(24 25 30 / 0.96); animation: in 0.28s var(--out); }
  dialog::backdrop { background: rgb(8 9 11 / 0.6); animation: dim 0.2s; }
  form { padding: 22px 24px 24px; }
  .top { display: flex; justify-content: space-between; align-items: center; margin-bottom: 12px; }
  .top .btn { background: none; margin-right: -8px; }
  h2 { font-size: 1.875rem; line-height: 2.125rem; }
  label { display: block; }
  label span { display: block; margin-bottom: 5px; }
  .grid { display: grid; grid-template-columns: 1fr 1fr; gap: 14px 16px; margin: 14px 0 20px; }
  .foot { display: flex; justify-content: flex-end; }
  @keyframes in { from { opacity: 0; transform: translateY(26px) scale(0.95); } }
  @keyframes dim { from { opacity: 0; } }
  @media (max-width: 600px) { .grid { grid-template-columns: 1fr; } }
</style>
