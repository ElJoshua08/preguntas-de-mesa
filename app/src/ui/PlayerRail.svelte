<script lang="ts">
  import { look } from '../lib/catalog'
  import { buzz } from '../lib/device'
  import type { PlayerId, PlayerView, Seat } from '../lib/types'

  let {
    players,
    turn,
    seats,
    enabled,
    ongive,
  }: {
    players: PlayerView[]
    turn: PlayerId
    seats: Seat[]
    enabled: boolean
    ongive: (player: PlayerId) => void
  } = $props()

  const GAP = 4
  const PAD = 5
  let rail: HTMLElement
  let thumb: HTMLElement
  let pointer: number | null = null
  let from = 0
  let dragged = false
  let dragX = $state<number | null>(null)
  let target = 0

  const index = $derived(players.findIndex((p) => p.id === turn))
  const away = (id: PlayerId) => seats.some((s) => s.player === id && s.own_phone && !s.connected)

  function move(e: PointerEvent) {
    if (e.pointerId !== pointer) return
    if (dragX === null) {
      if (Math.abs(e.clientX - from) < 8) return
      rail.setPointerCapture(e.pointerId)
      target = index
    }
    const box = rail.getBoundingClientRect()
    const width = thumb.offsetWidth
    const x = Math.max(0, Math.min(box.width - PAD * 2 - width, e.clientX - box.left - PAD - width / 2))
    const nearest = Math.round(x / (width + GAP))
    if (nearest !== target) buzz('tick')
    target = nearest
    dragX = x
  }
  function end(e: PointerEvent, cancelled = false) {
    if (e.pointerId !== pointer) return
    pointer = null
    if (dragX === null) return
    dragX = null
    // The click that follows a drag belongs to the drag.
    dragged = true
    setTimeout(() => (dragged = false))
    const player = players[target]
    if (!cancelled && player && player.id !== turn) ongive(player.id)
  }
</script>

<!-- Dragging is a shortcut; each player is a button. -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="rail"
  bind:this={rail}
  onpointerdown={(e) => {
    if (e.button || !enabled) return
    pointer = e.pointerId
    from = e.clientX
  }}
  onpointermove={move}
  onpointerup={end}
  onpointercancel={(e) => end(e, true)}
>
  <div
    class={['thumb', { drag: dragX !== null }]}
    bind:this={thumb}
    style:width="calc((100% - {PAD * 2 + GAP * (players.length - 1)}px) / {players.length})"
    style:transform={dragX === null ? `translateX(calc(${index * 100}% + ${index * GAP}px))` : `translateX(${dragX}px) scale(1.04)`}
  ></div>
  {#each players as player (player.id)}
    <button class={{ on: player.id === turn }}
      aria-label={player.id === turn ? `Le toca a ${player.name}` : `Dar el turno a ${player.name}`}
      aria-current={player.id === turn}
      disabled={!enabled}
      onclick={() => !dragged && player.id !== turn && ongive(player.id)}
    >
      <span class={{ skips: player.skipsNextTurn, away: away(player.id) }}>{player.name}</span>
      <div class="dots">
        {#each player.wedges as wedge (wedge)}<i style:background={look(wedge).color}></i>{/each}
      </div>
    </button>
  {/each}
</div>

<style>
  .rail {
    flex: none;
    position: relative;
    touch-action: none;
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: minmax(0, 1fr);
    gap: 4px;
    background: var(--fill);
    border-radius: 24px;
    padding: 5px;
  }
  .thumb {
    position: absolute;
    inset: 5px auto 5px 5px;
    border-radius: 19px;
    background: var(--raised);
    box-shadow: 0 2px 8px #0002;
    transition: transform 0.7s var(--spring);
  }
  .drag {
    transition: none;
  }
  button {
    position: relative;
    height: 52px;
    border-radius: 19px;
    font-size: 15px;
    font-weight: 600;
    color: var(--soft);
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 5px;
  }
  .on {
    color: var(--ink);
  }
  span {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .skips {
    text-decoration: line-through;
  }
  .away {
    opacity: 0.5;
  }
  .dots {
    display: flex;
    gap: 3px;
    height: 6px;
  }
  i {
    width: 6px;
    height: 6px;
    border-radius: 50%;
  }
</style>
