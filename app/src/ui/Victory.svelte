<script lang="ts">
  import { onMount } from 'svelte'
  import { COLORS } from '../lib/catalog'
  import { SPRING, animate, confetti, letters } from '../lib/motion'

  let {
    name,
    host,
    onagain,
    onchange,
    onundo,
  }: { name: string; host: boolean; onagain: () => void; onchange: () => void; onundo: () => void } = $props()

  const HEIGHTS = [0.8, 1, 0.7, 0.94, 0.76, 0.88]
  let screen: HTMLElement
  let title: HTMLElement
  let bars: HTMLElement

  onMount(() => {
    letters(title, `¡Gana ${name}!`)
    ;[...bars.children].forEach((bar, i) =>
      animate(bar, [{ transform: 'scaleY(0)' }, { transform: `scaleY(${HEIGHTS[i]})` }], {
        duration: 900,
        delay: i * 70,
        easing: SPRING,
        keep: true,
      }),
    )
    const timers = [0, 350, 800].map((delay, i) =>
      setTimeout(
        () => confetti(screen.clientWidth * [0.5, 0.25, 0.75][i]!, screen.clientHeight * 0.6, 40, COLORS),
        delay,
      ),
    )
    return () => timers.forEach(clearTimeout)
  })
</script>

<section class="screen" bind:this={screen}>
  <div class="bars" bind:this={bars}>
    {#each COLORS as color (color)}<i style:background={color}></i>{/each}
  </div>
  <h2 bind:this={title}>¡Gana {name}!</h2>
  <p>Seis quesitos y la pregunta del centro.</p>
  {#if host}
    <button class="big primary" onclick={onagain}>Otra partida</button>
    <button class="big" onclick={onchange}>Cambiar jugadores</button>
  {/if}
  <button class="undo" onclick={onundo}>Deshacer la última jugada</button>
</section>

<style>
  .screen {
    z-index: 4;
    background: var(--bg);
    justify-content: flex-end;
  }
  .bars {
    position: absolute;
    inset: 0 0 52%;
    display: grid;
    grid-template-columns: repeat(6, 1fr);
  }
  i {
    transform-origin: top;
  }
  h2 {
    font-size: clamp(44px, 13vw, 60px);
    line-height: 1;
    letter-spacing: -0.04em;
  }
  .undo {
    min-height: 44px;
    color: var(--soft);
    font-weight: 600;
  }
</style>
