<script lang="ts">
  import { onMount } from 'svelte'
  import { COLORS, ICONS } from '../lib/catalog'
  import { SPRING, animate, letters } from '../lib/motion'
  import { preferences } from '../lib/preferences.svelte'
  import { isDark } from '../lib/theme'
  import Sign from '../stop/Sign.svelte'
  import Icon from '../ui/Icon.svelte'

  export type Place = 'questions' | 'stop'

  let { playing, onopen }: { /** What is going on in the game left open, if there is one. */ playing: string | null; onopen: (place: Place, card: HTMLElement) => void } = $props()

  let title: HTMLElement
  let list: HTMLElement

  onMount(() => {
    letters(title, 'Sobremesa')
    ;[...list.children].forEach((card, i) =>
      animate(card, [{ opacity: 0, transform: `translateY(40px) scale(.88)` }, { opacity: 1, transform: 'none' }], {
        duration: 780,
        delay: 60 + i * 70,
        easing: SPRING,
      }),
    )
  })
</script>

<section class="screen home">
  <h1 bind:this={title}>Sobremesa</h1>
  <div class="bento" bind:this={list}>
    <button class="tall questions" onclick={(e) => onopen('questions', e.currentTarget)}>
      <span class="art" aria-hidden="true">
        <span class="fan">
          {#each COLORS as color, i (color)}<i style:background={color} style:--i={i - 2.5}>{i === 5 ? '?' : ''}</i>{/each}
        </span>
      </span>
      <b>Trivial</b>
      <small>{playing ?? 'Preguntas, quesitos y comodines'}</small>
    </button>
    <button class="big-tile stop" onclick={(e) => onopen('stop', e.currentTarget)}>
      <span class="art" aria-hidden="true"><span class="sign"><Sign mood="calm" /></span></span>
      <b>Stop</b>
      <small>Una letra y a escribir</small>
    </button>
    <button class={['small', 'theme', { dark: isDark() }]} aria-label={isDark() ? 'Poner el modo claro' : 'Poner el modo oscuro'} onclick={() => preferences.setTheme(isDark() ? 'light' : 'dark')}>
      <span>{isDark() ? 'De noche' : 'De día'}</span>
      <Icon path={isDark() ? ICONS.moon : ICONS.sun} />
    </button>
  </div>
</section>

<style>
  h1 {
    padding-top: 8px;
    font-size: clamp(34px, 9.6vw, 42px);
    line-height: 1.05;
    letter-spacing: -0.035em;
  }
  /* Every game picks a size, and the gaps are filled with whatever fits. */
  .bento {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    grid-auto-rows: clamp(84px, 13.5vh, 112px);
    grid-auto-flow: dense;
    align-content: start;
    gap: 12px;
    margin: 0 -16px;
    padding: 0 16px;
  }
  .tall {
    grid-row: span 4;
  }
  .big-tile {
    grid-row: span 3;
  }
  .bento > button {
    position: relative;
    overflow: hidden;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 3px;
    padding: 18px;
    border-radius: 30px;
    text-align: left;
    transition: transform 0.5s var(--spring);
  }
  .bento > button:active {
    transform: scale(0.96);
  }
  .questions {
    background: linear-gradient(165deg, #9a62ff, #7030e0);
    color: #fff;
  }
  .stop {
    background: linear-gradient(165deg, #ffdc66, #ffc21a);
    color: #2b1d02;
  }
  b {
    font-size: 32px;
    line-height: 1.05;
    font-weight: 750;
    letter-spacing: -0.035em;
  }
  small {
    font-size: 15px;
    line-height: 1.25;
    font-weight: 550;
  }
  .art {
    flex: 1;
    min-height: 0;
    align-self: stretch;
    display: grid;
    place-items: center;
  }
  .sign {
    width: 100%;
    max-width: 210px;
    aspect-ratio: 1;
    transition: transform 0.5s var(--spring);
  }
  .stop:active .sign {
    transform: rotate(-9deg) scale(1.08);
  }
  .fan {
    position: relative;
    width: 84px;
    height: 118px;
    scale: 0.82;
  }
  .fan i {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    border-radius: 18px;
    border: 4px solid #fff;
    font: 700 62px Letters, ui-rounded, system-ui, sans-serif;
    color: #2b1d02;
    box-shadow: 0 4px 10px #2a0a5c40;
    transform-origin: 50% 130%;
    transform: rotate(calc(var(--i) * 8deg));
    transition: transform 0.5s var(--spring);
  }
  .questions:active .fan i {
    transform: rotate(calc(var(--i) * 13deg)) translateY(-8px);
  }
  .bento > .theme {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
    background: linear-gradient(165deg, #8fd4ff, #4aa8ff);
    color: #07264a;
    font-size: 18px;
    font-weight: 700;
  }
  .bento > .theme.dark {
    background: linear-gradient(165deg, #3c3290, #262063);
    color: #e9e4ff;
  }
  .theme :global(svg) {
    flex: none;
    width: 38px;
    fill: #ffd84a;
    stroke: #ffd84a;
  }
  @media (min-width: 700px) {
    :global(#app:has(> .home)) {
      max-width: 860px;
    }
    .bento {
      grid-template-columns: repeat(3, minmax(0, 1fr));
      grid-auto-rows: 116px;
    }
    .tall {
      grid-column: span 2;
    }
    .questions .fan {
      scale: 1.6;
    }
  }
</style>
