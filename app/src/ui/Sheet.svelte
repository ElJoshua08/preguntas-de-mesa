<script lang="ts">
  import type { Snippet } from 'svelte'
  import { onMount } from 'svelte'
  import { ICONS } from '../lib/catalog'
  import { OUT, animate } from '../lib/motion'
  import Icon from './Icon.svelte'

  let { title, onclose, children }: { title: string; onclose: () => void; children: Snippet } = $props()
  let panel: HTMLElement
  let dialog: HTMLDialogElement

  onMount(() => {
    dialog.showModal()
    void animate(panel, [{ transform: 'translateY(100%)' }, { transform: 'none' }], { duration: 380, easing: OUT })
  })
</script>

<dialog
  bind:this={dialog}
  aria-label={title}
  oncancel={(e) => {
    e.preventDefault()
    onclose()
  }}
  onclick={(e) => e.target === dialog && onclose()}
>
  <div class="panel" bind:this={panel}>
    <div class="top">
      <h2>{title}</h2>
      <button class="round" aria-label="Cerrar" onclick={onclose}><Icon path={ICONS.close} /></button>
    </div>
    {@render children()}
  </div>
</dialog>

<style>
  dialog {
    width: 100%;
    max-width: 480px;
    height: 100%;
    max-height: none;
    margin: auto;
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    overflow: hidden;
  }
  dialog::backdrop {
    background: #0007;
  }
  .panel {
    position: absolute;
    inset: auto 0 0;
    max-height: 92%;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 18px 16px max(20px, env(safe-area-inset-bottom));
    background: var(--bg);
    border-radius: 32px 32px 0 0;
  }
  .top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding-left: 4px;
  }
  h2 {
    font-size: 24px;
    letter-spacing: -0.02em;
  }
</style>
