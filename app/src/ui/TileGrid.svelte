<script lang="ts">
  import { onMount } from 'svelte'
  import { CATEGORIES } from '../lib/catalog'
  import { buzz } from '../lib/device'
  import { SPRING, animate, calm, tileOf } from '../lib/motion'
  import type { Category } from '../lib/types'
  import Icon from './Icon.svelte'

  const HOLD_MS = 440
  const IDLE_MS = 7000

  let {
    enabled,
    resting,
    onpick,
  }: { enabled: boolean; resting: boolean; onpick: (category: Category, held: boolean) => void } = $props()

  let grid: HTMLElement
  let over = $state<Category | null>(null)
  let held = $state(false)
  let pointer: number | null = null
  let timer: ReturnType<typeof setTimeout> | undefined
  let idleSince = Date.now()

  function release() {
    clearTimeout(timer)
    over = null
    held = false
  }
  function enter(category: Category | null) {
    release()
    over = category
    if (!category) return
    timer = setTimeout(() => {
      held = true
      buzz('tap')
    }, HOLD_MS)
  }
  function under(e: PointerEvent): Category | null {
    const tile = document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>('[data-tile]')
    return (tile?.dataset.tile as Category | undefined) ?? null
  }
  function lean(e: PointerEvent) {
    const tile = over && tileOf(over)
    if (!tile) return
    const box = tile.getBoundingClientRect()
    const x = (e.clientX - box.left) / box.width
    const y = (e.clientY - box.top) / box.height
    tile.style.setProperty('--x', `${x * 100}%`)
    tile.style.setProperty('--y', `${y * 100}%`)
    tile.style.setProperty('--ry', `${(x - 0.5) * 22}deg`)
    tile.style.setProperty('--rx', `${(0.5 - y) * 22}deg`)
  }

  function start(e: PointerEvent) {
    idleSince = Date.now()
    if (e.button || pointer !== null || !enabled) return
    const category = under(e)
    if (!category) return
    pointer = e.pointerId
    grid.setPointerCapture(pointer)
    enter(category)
    lean(e)
  }
  function move(e: PointerEvent) {
    if (e.pointerId !== pointer) return
    const category = under(e)
    if (category !== over) {
      enter(category)
      if (category) buzz('tick')
    }
    lean(e)
  }
  function end(e: PointerEvent) {
    if (e.pointerId !== pointer) return
    pointer = null
    const [category, wasHeld] = [over, held]
    release()
    if (category && enabled) onpick(category, wasHeld)
  }

  export function deal(delay = 0) {
    CATEGORIES.forEach(({ id }, i) => {
      const tile = tileOf(id)
      if (!tile) return
      void animate(
        tile,
        [
          { opacity: 0, transform: `translateY(50px) rotate(${i % 2 ? 5 : -5}deg) scale(.86)` },
          { opacity: 1, transform: 'none' },
        ],
        { duration: 760, delay: delay + i * 48, easing: SPRING },
      )
    })
  }

  onMount(() => {
    // A quiet wave invites a touch when nobody has moved for a while.
    const wave = setInterval(() => {
      if (calm() || !resting || !enabled || document.hidden || Date.now() - idleSince < IDLE_MS) return
      idleSince = Date.now()
      CATEGORIES.forEach(({ id }, i) => {
        const tile = tileOf(id)
        if (!tile) return
        void animate(tile, [{ transform: 'none' }, { transform: 'scale(1.045)' }, { transform: 'none' }], {
          duration: 620,
          delay: ((i >> 1) + (i % 2)) * 95,
          easing: 'ease-in-out',
        })
      })
    }, 1000)
    return () => {
      clearInterval(wave)
      clearTimeout(timer)
    }
  })
  $effect(() => {
    if (!enabled) {
      pointer = null
      release()
    }
  })
</script>

<!-- The tiles are the buttons; the grid only follows a finger sliding across them. -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class={['grid', { enabled }]}
  bind:this={grid}
  onpointerdown={start}
  onpointermove={move}
  onpointerup={end}
  onpointercancel={() => {
    pointer = null
    release()
  }}
  oncontextmenu={(e) => e.preventDefault()}
>
  {#each CATEGORIES as category, i (category.id)}
    <button
      class={[`tile icon-${i}`, { down: over === category.id, held: over === category.id && held }]}
      data-tile={category.id}
      style:--c={category.color}
      style:--f={category.ink}
      disabled={!enabled}
      onclick={(e) => e.detail === 0 && onpick(category.id, false)}
    >
      <Icon path={category.icon} />
      <b>{category.name}</b>
    </button>
  {/each}
</div>

<style>
  .grid {
    flex: 1;
    display: grid;
    grid-template: repeat(3, minmax(0, 1fr)) / repeat(2, minmax(0, 1fr));
    gap: 12px;
    touch-action: none;
  }
  .grid:not(.enabled) .tile {
    opacity: 0.55;
  }
  .tile {
    position: relative;
    overflow: hidden;
    border-radius: 28px;
    background: var(--c);
    color: var(--f);
    text-align: left;
    hyphens: auto;
    overflow-wrap: anywhere;
    padding: 16px 14px 16px 16px;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    transition: transform 0.55s var(--spring), opacity 0.3s;
  }
  .down {
    transform: perspective(500px) rotateX(var(--rx, 0deg)) rotateY(var(--ry, 0deg)) scale(0.95);
    transition: transform 0.16s ease-out;
  }
  .held {
    transform: scale(1.04);
  }
  .tile::before {
    content: '';
    position: absolute;
    inset: 0;
    background: var(--f);
    opacity: 0.2;
    transform: scaleY(0);
    transform-origin: bottom;
  }
  .down::before {
    transform: none;
    transition: transform 0.32s 0.12s linear;
  }
  .held::before {
    opacity: 0.26;
  }
  .tile::after {
    content: '';
    position: absolute;
    width: 220px;
    height: 220px;
    left: calc(var(--x, 50%) - 110px);
    top: calc(var(--y, 50%) - 110px);
    border-radius: 50%;
    background: radial-gradient(#fff, #fff0 68%);
    opacity: 0;
    transform: scale(0.4);
    transition: opacity 0.45s, transform 0.6s;
  }
  .down::after {
    opacity: 0.38;
    transform: none;
    transition-duration: 0.12s, 0.35s;
  }
  .tile :global(svg) {
    width: clamp(38px, 11vw, 50px);
    position: relative;
    transform-origin: 50% 60%;
  }
  b {
    position: relative;
    font-size: clamp(16px, 4.7vw, 19px);
    line-height: 1.15;
    font-weight: 650;
    letter-spacing: -0.015em;
  }
  .down :global(svg) {
    animation: roll 0.9s var(--spring) both;
  }
  .icon-1.down :global(svg) {
    animation-name: clap;
  }
  .icon-2.down :global(svg) {
    animation-name: hop;
  }
  .icon-3.down :global(svg) {
    animation-name: paint;
  }
  .icon-4.down :global(svg) {
    animation-name: sway;
  }
  @keyframes roll {
    to { transform: rotate(180deg) scale(1.12); }
  }
  @keyframes clap {
    25% { transform: rotate(-16deg); }
    50% { transform: rotate(6deg) scale(1.1); }
    to { transform: scale(1.12); }
  }
  @keyframes hop {
    35% { transform: translateY(-10px) scale(1.05, 1.12); }
    60% { transform: scale(1.18, 0.92); }
    to { transform: scale(1.12); }
  }
  @keyframes paint {
    25% { transform: translate(9px, 4px) rotate(14deg); }
    55% { transform: translate(-5px, 2px) rotate(-12deg); }
    to { transform: scale(1.12); }
  }
  @keyframes sway {
    25% { transform: rotate(18deg); }
    55% { transform: rotate(-12deg); }
    to { transform: rotate(4deg) scale(1.12); }
  }
</style>
