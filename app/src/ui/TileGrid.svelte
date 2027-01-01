<script lang="ts">
  import { onMount } from 'svelte'
  import { CATEGORIES, ICONS } from '../lib/catalog'
  import { buzz } from '../lib/device'
  import { SPRING, animate, calm, tileOf } from '../lib/motion'
  import type { Category } from '../lib/types'
  import Icon from './Icon.svelte'

  const HOLD_MS = 440
  const IDLE_MS = 7000

  let {
    enabled,
    resting,
    holdable,
    onpick,
  }: { enabled: boolean; resting: boolean; holdable: boolean; onpick: (category: Category, special: boolean) => void } = $props()

  let grid: HTMLElement
  let over = $state<Category | null>(null)
  let held = $state(false)
  let pointer: number | null = null
  let timer: ReturnType<typeof setTimeout> | undefined
  let idleSince = Date.now()

  function enter(category: Category | null) {
    clearTimeout(timer)
    held = false
    over = category
    if (!category || !holdable) return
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
    const [category, special] = [over, held]
    enter(null)
    if (category && enabled) onpick(category, special)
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
      clearTimeout(timer)
      clearInterval(wave)
    }
  })
  $effect(() => {
    if (!enabled) {
      pointer = null
      enter(null)
    }
  })
</script>

<!-- The tiles are the buttons; the grid only follows a finger sliding across them. -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class={['grid', { enabled, holdable }]}
  bind:this={grid}
  onpointerdown={start}
  onpointermove={move}
  onpointerup={end}
  onpointercancel={() => {
    pointer = null
    enter(null)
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
      onclick={(e) => e.detail === 0 && onpick(category.id, e.shiftKey && holdable)}
    >
      <span class="ghost"><Icon path={category.icon} /></span>
      <Icon path={category.icon} />
      <b>{category.name}</b>
      <span class="special" aria-hidden="true"><Icon path={ICONS.star} />Especial</span>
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
    background: linear-gradient(155deg, color-mix(in srgb, var(--c) 80%, #fff), var(--c) 50%, color-mix(in srgb, var(--c) 88%, #000));
    box-shadow: inset 0 -6px 0 #0000002e, inset 0 2px 0 #ffffff4d;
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
    transition: transform 0.45s var(--spring);
  }
  .special {
    position: absolute;
    right: 12px;
    top: 12px;
    display: flex;
    align-items: center;
    gap: 5px;
    padding: 6px 11px 6px 8px;
    border-radius: 16px;
    background: var(--f);
    color: var(--c);
    font-size: 14px;
    font-weight: 700;
    opacity: 0;
    transform: scale(0.4);
    transition: opacity 0.15s, transform 0.45s var(--spring);
  }
  .held .special {
    opacity: 1;
    transform: none;
  }
  .tile .special :global(svg) {
    width: 17px;
    animation: none;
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
  .holdable .down::before {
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
  .tile .ghost {
    position: absolute;
    right: -26px;
    top: -14px;
    opacity: 0.17;
    transform: rotate(-14deg);
  }
  .tile .ghost :global(svg) {
    width: 128px;
    stroke-width: 1.4;
    animation: none;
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
