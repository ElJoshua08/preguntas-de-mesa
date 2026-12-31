<script lang="ts">
  import { ICONS } from '../lib/catalog'
  import { preferences, type Theme } from '../lib/preferences.svelte'
  import Icon from './Icon.svelte'

  const THEMES: { id: Theme; name: string; icon: string }[] = [
    { id: 'light', name: 'Claro', icon: ICONS.sun },
    { id: 'dark', name: 'Oscuro', icon: ICONS.moon },
    { id: 'auto', name: 'Automático', icon: ICONS.phone },
  ]
</script>

<div class="themes" role="group" aria-label="Aspecto">
  {#each THEMES as { id, name, icon } (id)}
    <button aria-pressed={preferences.theme === id} onclick={() => preferences.setTheme(id)}><Icon path={icon} />{name}</button>
  {/each}
</div>

<style>
  .themes {
    display: grid;
    grid-template-columns: 1fr 1fr 1.25fr;
    gap: 4px;
    padding: 5px;
    border-radius: 24px;
    background: var(--fill);
  }
  button {
    min-height: 48px;
    border-radius: 19px;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    font-size: 15px;
    font-weight: 600;
    color: var(--soft);
  }
  button[aria-pressed='true'] {
    background: var(--accent);
    color: var(--on-accent);
  }
  button :global(svg) {
    flex: none;
    width: 20px;
  }
</style>
