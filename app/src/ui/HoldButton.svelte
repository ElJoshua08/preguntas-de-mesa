<script lang="ts">
  import { buzz } from '../lib/device'

  const HOLD_MS = 500
  let { label, hint, onhold }: { label: string; hint: string; onhold: () => void } = $props()
  let pointer: number | null = null
  let down = $state(false)
  let short = $state(false)
  let timer: ReturnType<typeof setTimeout> | undefined
  let from = { x: 0, y: 0 }

  function release() {
    clearTimeout(timer)
    pointer = null
    down = false
  }
  function press(e: PointerEvent) {
    if (e.button || pointer !== null) return
    pointer = e.pointerId
    from = { x: e.clientX, y: e.clientY }
    down = true
    timer = setTimeout(() => {
      release()
      buzz('tap')
      onhold()
    }, HOLD_MS)
  }
  $effect(() => () => clearTimeout(timer))
</script>

<button
  class={['big', { down }]}
  onpointerdown={press}
  onpointermove={(e) => e.pointerId === pointer && Math.hypot(e.clientX - from.x, e.clientY - from.y) > 30 && release()}
  onpointerup={(e) => {
    if (e.pointerId !== pointer) return
    release()
    short = true
  }}
  onpointercancel={release}
  onpointerleave={release}
  oncontextmenu={(e) => e.preventDefault()}
  onclick={(e) => e.detail === 0 && onhold()}
>
  <span>{short ? hint : label}</span>
</button>

<style>
  .big {
    background: color-mix(in srgb, currentColor 18%, transparent);
  }
  .big::before {
    content: '';
    position: absolute;
    inset: 0;
    background: currentColor;
    opacity: 0.35;
    transform: scaleX(0);
    transform-origin: left;
    transition: transform 0.2s;
  }
  .down::before {
    transform: none;
    transition: transform 0.5s linear;
  }
  span {
    position: relative;
  }
</style>
