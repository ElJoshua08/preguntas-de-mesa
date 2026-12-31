<script lang="ts">
  import { ICONS } from '../lib/catalog'
  import type { PlayerId, Seat } from '../lib/types'
  import Icon from './Icon.svelte'

  let {
    players,
    controls,
    seats,
    onclaim,
  }: {
    players: { id: PlayerId; name: string }[]
    controls: PlayerId[]
    seats: Seat[]
    onclaim: (players: PlayerId[]) => void
  } = $props()

  const taken = (id: PlayerId) => !controls.includes(id) && seats.some((s) => s.player === id && s.own_phone)
  const toggle = (id: PlayerId) =>
    onclaim(controls.includes(id) ? controls.filter((c) => c !== id) : [...controls, id])
</script>

<ul>
  {#each players as player (player.id)}
    <li>
      <button aria-pressed={controls.includes(player.id)} disabled={taken(player.id)} onclick={() => toggle(player.id)}>
        <span>{player.name}</span>
        {#if taken(player.id)}<small>En otro móvil</small>
        {:else if controls.includes(player.id)}<Icon path={ICONS.yes} />{/if}
      </button>
    </li>
  {/each}
</ul>

<style>
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 8px;
  }
  button {
    width: 100%;
    min-height: 60px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 0 20px;
    border-radius: 22px;
    background: var(--fill);
    font-size: 19px;
    font-weight: 600;
  }
  button[aria-pressed='true'] {
    background: var(--accent);
    color: var(--on-accent);
  }
  button:disabled {
    opacity: 0.5;
  }
  button :global(svg) {
    width: 24px;
  }
</style>
