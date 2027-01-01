<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { COLORS, ICONS } from '../lib/catalog'
  import { buzz } from '../lib/device'
  import { centerOf, confetti, rise } from '../lib/motion'
  import { preferences } from '../lib/preferences.svelte'
  import Icon from '../ui/Icon.svelte'
  import Sheet from '../ui/Sheet.svelte'
  import { CATEGORIES, LETTERS, Round, TIMES } from './round.svelte'
  import Sign, { type Mood } from './Sign.svelte'

  let { onhome }: { onhome: () => void } = $props()

  const PASSING = 16
  const POINTS = [
    ['Eres el único con respuesta', 20],
    ['Nadie más ha puesto tu palabra', 10],
    ['Palabra repetida', 5],
    ['En blanco', 0],
  ] as const

  const round = new Round()
  let sign: Sign
  let button: HTMLElement
  let sheet = $state<'categories' | 'letters' | 'points' | null>(null)
  let shown = $state(round.letter)
  /** Someone has called it, or time has run out. A letter kept from another day is not news. */
  let called = $state(false)
  let gone = false

  const mood = $derived<Mood>(
    round.phase === 'drawing' ? 'dizzy' : called && round.phase === 'over' ? 'shouting' : round.hurry ? 'nervous' : round.phase === 'playing' ? 'proud' : 'calm',
  )
  const message = $derived.by(() => {
    if (round.phase === 'drawing') return '¿Cuál saldrá?'
    if (round.phase === 'playing') return `¡Con la ${round.letter}!`
    if (called) return '¡Stop! Bolis arriba'
    if (!round.letters.length) return 'No quedan letras'
    return round.letter ? `La última fue la ${round.letter}` : '¿Listos?'
  })
  const action = $derived(round.phase === 'drawing' ? 'Sorteando…' : round.timed ? '¡Stop!' : !round.letters.length ? 'Recuperar las letras' : round.letter ? 'Otra letra' : 'Sacar letra')

  async function press() {
    if (round.phase === 'drawing') return
    if (round.timed) return round.finish()
    if (!round.letters.length) {
      round.reset()
      round.removeHard()
      shown = ''
      called = false
      return
    }
    const drawn = round.draw(PASSING)
    if (!drawn) return
    called = false
    shown = ''
    await sign.spin(drawn.letter, drawn.before)
    if (gone) return
    shown = drawn.letter
    round.play()
    await tick()
    sign.present()
    confetti(...centerOf(button), 30, COLORS)
  }

  /** The Android back button. */
  export function back(): void {
    if (sheet) sheet = null
    else onhome()
  }

  $effect(() => {
    if (round.phase === 'playing') called = true
  })
  let sounded = false
  $effect(() => {
    const over = round.phase === 'over' && called
    if (over && !sounded) buzz('miss')
    sounded = over
  })
  $effect(() => {
    if (round.hurry && round.remaining <= 5) buzz('tick')
  })
  onMount(() => () => {
    gone = true
    round.halt()
  })
</script>

<section class="screen">
  <header>
    <button class="round" aria-label="Volver a los juegos" onclick={onhome}><Icon path={ICONS.back} /></button>
    <h1>Stop</h1>
    <button
      class="round"
      aria-label="Sonido"
      aria-pressed={!preferences.muted}
      onclick={() => {
        preferences.muted = !preferences.muted
        preferences.save()
      }}><Icon path={preferences.muted ? ICONS.muted : ICONS.sound} /></button>
  </header>

  <div class="stage">
    <button class="sign" bind:this={button} aria-label={action} disabled={round.phase === 'drawing'} onclick={press}>
      <Sign bind:this={sign} {mood} letter={shown} left={round.seconds ? round.left : 1} />
    </button>
    <p class={['message', { hurry: round.hurry }]}>
      {#if round.timed}
        <span role="timer">{round.remaining} s</span>
      {:else}
        {#key message}<span {@attach rise}>{message}</span>{/key}
      {/if}
    </p>
    <p class="heard" aria-live="assertive">{round.phase === 'playing' ? `Con la ${round.letter}` : called && round.phase === 'over' ? 'Stop' : ''}</p>
  </div>

  <button class="topics" aria-label="Cambiar las categorías" onclick={() => (sheet = 'categories')}>
    {#each round.categories as category (category)}<span>{category}</span>{:else}<span>Elige categorías</span>{/each}
  </button>

  <button class={['big', 'primary', { call: round.timed }]} disabled={round.phase === 'drawing'} onclick={press}>{action}</button>

  <div class="times" role="group" aria-label="Tiempo para escribir">
    <i style:transform="translateX({TIMES.indexOf(round.seconds) * 100}%)"></i>
    {#each TIMES as seconds (seconds)}
      <button aria-pressed={round.seconds === seconds} onclick={() => round.setTime(seconds)}>{seconds ? `${seconds} s` : 'Sin prisa'}</button>
    {/each}
  </div>

  <div class="pair">
    <button class="big" disabled={round.phase === 'drawing'} onclick={() => (sheet = 'letters')}>Letras <small>{round.letters.length}</small></button>
    <button class="big" onclick={() => (sheet = 'points')}>Puntos</button>
  </div>
</section>

{#if sheet === 'categories'}
  <Sheet title="Categorías" onclose={() => (sheet = null)}>
    <p>Jugáis con {round.categories.length}. Toca para poner o quitar.</p>
    <div class="chips">
      {#each CATEGORIES as category (category)}
        <button aria-pressed={round.categories.includes(category)} onclick={() => round.toggleCategory(category)}>{category}</button>
      {/each}
    </div>
    <div class="pair">
      <button class="big" onclick={() => round.drawCategories()}>Sortear 7</button>
      <button class="big" onclick={() => round.classicCategories()}>Las clásicas</button>
    </div>
  </Sheet>
{:else if sheet === 'letters'}
  <Sheet title="Letras que quedan" onclose={() => (sheet = null)}>
    <p>Toca una letra para quitarla o devolverla.</p>
    <div class="letters">
      {#each LETTERS as letter, i (letter)}
        <button style:--c={COLORS[i % COLORS.length]} aria-pressed={!round.used.includes(letter)} onclick={() => round.toggleLetter(letter)}>{letter}</button>
      {/each}
    </div>
    <div class="pair">
      <button class="big" onclick={() => round.removeHard()}>Sin Ñ, K, W, X, Y</button>
      <button
        class="big"
        onclick={() => {
          round.reset()
          shown = ''
          called = false
        }}>Reiniciar</button>
    </div>
  </Sheet>
{:else if sheet === 'points'}
  <Sheet title="Puntos" onclose={() => (sheet = null)}>
    <dl>
      {#each POINTS as [what, points] (what)}<div><dt>{what}</dt><dd>{points}</dd></div>{/each}
    </dl>
  </Sheet>
{/if}

<style>
  .screen {
    background: radial-gradient(70% 42% at 50% 30%, #ff5a6e4d, transparent);
  }
  header {
    display: grid;
    grid-template-columns: 44px 1fr 44px;
    align-items: center;
    text-align: center;
  }
  h1 {
    font-size: 24px;
    letter-spacing: -0.02em;
  }
  .stage {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 14px;
  }
  .sign {
    flex: 0 1 300px;
    min-height: 120px;
    aspect-ratio: 1;
    max-width: 78vw;
    border-radius: 30%;
    transition: transform 0.45s var(--spring);
  }
  .sign:active:not(:disabled) {
    transform: scale(0.94);
  }
  .message {
    min-height: 1.3em;
    font-size: 26px;
    line-height: 1.3;
    font-weight: 700;
    letter-spacing: -0.02em;
    font-variant-numeric: tabular-nums;
  }
  .message span {
    display: inline-block;
  }
  .hurry {
    color: var(--danger);
  }
  .heard {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
  .topics {
    flex: none;
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 6px;
    max-height: 104px;
    overflow: hidden;
  }
  .topics span {
    padding: 5px 12px;
    border-radius: 15px;
    background: var(--fill);
    font-size: 14px;
    font-weight: 600;
  }
  .call {
    background: #ee2f4a;
    color: #fff;
    box-shadow: inset 0 -5px 0 #b3122e;
  }
  .times {
    flex: none;
    position: relative;
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    padding: 4px;
    border-radius: 26px;
    background: var(--fill);
  }
  .times i {
    position: absolute;
    inset: 4px auto 4px 4px;
    width: calc((100% - 8px) / 4);
    border-radius: 22px;
    background: var(--off);
    transition: transform 0.38s var(--glide);
  }
  .times button {
    position: relative;
    height: 44px;
    font-size: 15px;
    font-weight: 600;
    color: var(--soft);
  }
  .times [aria-pressed='true'] {
    color: var(--ink);
  }
  .pair {
    flex: none;
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  .pair .big {
    min-height: 52px;
    padding: 0 10px;
    font-size: 16px;
  }
  small {
    margin-left: 4px;
    color: var(--soft);
    font-size: inherit;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .chips button {
    min-height: 44px;
    padding: 6px 15px;
    border-radius: 22px;
    background: var(--fill);
    font-size: 16px;
    font-weight: 600;
    text-align: left;
    transition: transform 0.4s var(--spring), background 0.2s;
  }
  .chips [aria-pressed='true'] {
    background: #d9203c;
    color: #fff;
  }
  .chips button:active,
  .letters button:active {
    transform: scale(0.9);
  }
  .letters {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: 7px;
  }
  .letters button {
    height: 46px;
    border-radius: 15px;
    background: color-mix(in srgb, var(--c) 30%, var(--sheet));
    font: 700 23px Letters, ui-rounded, system-ui, sans-serif;
    transition: transform 0.4s var(--spring), background 0.2s, opacity 0.2s;
  }
  .letters [aria-pressed='false'] {
    background: none;
    opacity: 0.38;
    text-decoration: line-through;
  }
  dl {
    margin: 0;
  }
  dl div {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    min-height: 54px;
    padding: 0 4px;
  }
  dl div + div {
    border-top: 1px solid var(--sheet-fill);
  }
  dd {
    margin: 0;
    font-size: 24px;
    font-weight: 700;
  }
  @media (max-height: 640px) {
    .topics {
      max-height: 32px;
    }
  }
</style>
