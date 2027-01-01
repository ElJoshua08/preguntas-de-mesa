<script lang="ts">
  import { flip } from 'svelte/animate'
  import { look, playerColor } from '../lib/catalog'
  import { buzz } from '../lib/device'
  import { calm } from '../lib/motion'
  import type { PlayerId, PlayerView, Seat } from '../lib/types'

  let {
    players,
    turn,
    seats,
    enabled,
    ongive,
    onmove,
  }: {
    players: PlayerView[]
    turn: PlayerId
    seats: Seat[]
    enabled: boolean
    ongive: (player: PlayerId) => void
    onmove: (player: PlayerId, to: number) => void
  } = $props()

  const GAP = 4
  const PAD = 5
  const LIFT_MS = 380
  let rail: HTMLElement
  let thumb: HTMLElement
  let pointer: number | null = null
  let from = 0
  let dragged = false
  let dragX = $state<number | null>(null)
  let target = 0

  /** Someone picked up with a long press, and the order as it would be if dropped now. */
  let lifted = $state<PlayerId | null>(null)
  let order = $state<PlayerId[] | null>(null)
  let timer: ReturnType<typeof setTimeout> | undefined
  const shown = $derived(order ? order.flatMap((id) => players.find((p) => p.id === id) ?? []) : players)

  const index = $derived(shown.findIndex((p) => p.id === turn))
  const away = (id: PlayerId) => seats.some((s) => s.player === id && s.own_phone && !s.connected)

  function start(e: PointerEvent) {
    if (e.button || !enabled || pointer !== null) return
    pointer = e.pointerId
    from = e.clientX
    const id = (e.target as Element).closest<HTMLElement>('[data-player]')?.dataset.player
    if (id === undefined) return
    clearTimeout(timer)
    timer = setTimeout(() => {
      rail.setPointerCapture(e.pointerId)
      order = players.map((p) => p.id)
      lifted = Number(id)
      buzz('tap')
    }, LIFT_MS)
  }
  function reorder(e: PointerEvent) {
    if (!order || lifted === null) return
    const box = rail.getBoundingClientRect()
    const slot = (box.width - PAD * 2 + GAP) / order.length
    const to = Math.max(0, Math.min(order.length - 1, Math.floor((e.clientX - box.left - PAD) / slot)))
    if (order[to] === lifted) return
    const others = order.filter((id) => id !== lifted)
    others.splice(to, 0, lifted)
    order = others
    buzz('tick')
  }
  function drop(cancelled: boolean) {
    const id = lifted
    const to = order?.indexOf(id!) ?? -1
    lifted = null
    if (cancelled || id === null || to < 0 || players[to]?.id === id) {
      order = null
      return
    }
    onmove(id, to)
    // The game answers with the new order; if it refuses, the old one comes back.
    timer = setTimeout(() => (order = null), 1500)
  }
  $effect(() => {
    void players
    order = null
    lifted = null
  })

  function move(e: PointerEvent) {
    if (e.pointerId !== pointer) return
    if (lifted !== null) return reorder(e)
    if (dragX === null) {
      if (Math.abs(e.clientX - from) < 8) return
      clearTimeout(timer)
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
    clearTimeout(timer)
    if (dragX === null && lifted === null) return
    // The click that follows a drag belongs to the drag.
    dragged = true
    setTimeout(() => (dragged = false))
    if (lifted !== null) return drop(cancelled)
    dragX = null
    const player = shown[target]
    if (!cancelled && player && player.id !== turn) ongive(player.id)
  }
</script>

<!-- Dragging is a shortcut; each player is a button. -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="rail"
  bind:this={rail}
  onpointerdown={start}
  oncontextmenu={(e) => e.preventDefault()}
  onpointermove={move}
  onpointerup={end}
  onpointercancel={(e) => end(e, true)}
>
  <div
    class={['thumb', { drag: dragX !== null }]}
    bind:this={thumb}
    style:background={playerColor(turn)}
    style:width="calc((100% - {PAD * 2 + GAP * (players.length - 1)}px) / {players.length})"
    style:transform={dragX === null ? `translateX(calc(${index * 100}% + ${index * GAP}px))` : `translateX(${dragX}px) scale(1.04)`}
  ></div>
  {#each shown as player (player.id)}
    <button class={{ on: player.id === turn, lifted: player.id === lifted }}
      data-player={player.id}
      animate:flip={{ duration: calm() ? 0 : 220 }}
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
    box-shadow: inset 0 -4px 0 #0000001f;
    transition: transform 0.42s var(--glide), background 0.3s;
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
    transition: color 0.2s;
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 5px;
  }
  .on {
    color: #1e1438;
  }
  .lifted {
    z-index: 1;
    background: var(--off);
    color: var(--ink);
    box-shadow: 0 6px 18px #0005;
    scale: 1.1;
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
