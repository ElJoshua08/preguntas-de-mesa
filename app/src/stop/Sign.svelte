<script lang="ts">
  import { buzz } from '../lib/device'
  import { SPRING, animate, calm } from '../lib/motion'

  export type Mood = 'calm' | 'dizzy' | 'proud' | 'nervous' | 'shouting'

  let { mood, letter = '', left = null }: { mood: Mood; letter?: string; left?: number | null } = $props()

  const STEP = 110
  const REEL_MS = 1700
  const OCTAGON = 'M66 20h68l46 46v68l-46 46H66l-46-46V66z'
  const id = $props.id()

  let body: SVGGElement
  let strip: SVGGElement
  let big = $state<SVGTextElement>()
  let reel = $state<string[]>([])
  const small = $derived(letter !== '' || reel.length > 0)

  /** Runs the letters past like a slot machine until `next` lands. Resolves when it has. */
  export async function spin(next: string, before: string[]): Promise<void> {
    if (calm()) return
    // One more above the last, for the reel to go a little too far and come back.
    reel = [...before, next, before[0] ?? next]
    void animate(
      body,
      [
        { transform: 'none' },
        { transform: 'scale(1.1,.86)', offset: 0.35, easing: 'ease-out' },
        { transform: 'translateY(-14px) scale(.94,1.07) rotate(-5deg)', offset: 0.65 },
        { transform: 'none' },
      ],
      { duration: 520 },
    )
    const ticks = before.map((_, i) => setTimeout(() => buzz('tick'), REEL_MS * (1 - (1 - i / before.length) ** 0.4)))
    await new Promise(requestAnimationFrame)
    await animate(
      strip,
      [{ transform: 'translateY(0px)' }, { transform: `translateY(${before.length * STEP}px)` }],
      { duration: REEL_MS, easing: 'cubic-bezier(.16,.84,.3,1.03)', keep: true },
    )
    ticks.forEach(clearTimeout)
    reel = []
  }

  /** The letter that has come out jumps up to show itself. */
  export function present(): void {
    buzz('hit')
    if (big) {
      void animate(
        big,
        [
          { transform: 'scale(1.5,.5)' },
          { transform: 'translateY(-26px) scale(.86,1.24) rotate(-7deg)', offset: 0.3, easing: 'ease-in' },
          { transform: 'scale(1.22,.8)', offset: 0.58, easing: 'ease-out' },
          { transform: 'translateY(-7px) scale(.96,1.05) rotate(3deg)', offset: 0.78 },
          { transform: 'none' },
        ],
        { duration: 760, easing: 'ease-out' },
      )
    }
    void animate(body, [{ transform: 'scale(.9)' }, { transform: 'none' }], { duration: 800, easing: SPRING })
  }
</script>

<svg class={['sign', mood, { small }]} viewBox="0 0 200 200" aria-hidden="true">
  <defs>
    <linearGradient id="{id}-red" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#ff7482" />
      <stop offset="1" stop-color="#ee2f4a" />
    </linearGradient>
    <clipPath id="{id}-inside"><path d="M30 74h140v88H30z" /></clipPath>
  </defs>
  {#if left !== null}
    <path class="track" d="M100 5h39l56 56v78l-56 56H61L5 139V61L61 5z" />
    <path class="ring" d="M100 5h39l56 56v78l-56 56H61L5 139V61L61 5z" pathLength="100" stroke-dasharray="100 200" stroke-dashoffset={100 * (1 - left)} style:opacity={left > 0 ? 1 : 0} />
  {/if}
  <g class="mover"><g class="body" bind:this={body}>
    <path d={OCTAGON} transform="translate(0 6)" fill="#b3122e" stroke="#b3122e" stroke-width="12" />
    <path d={OCTAGON} fill="url(#{id}-red)" stroke="url(#{id}-red)" stroke-width="12" />
    <path d="M67 21h66" stroke="#fff" stroke-opacity=".5" stroke-width="5" />
    <g class="face">
      <ellipse class="cheek" cx="54" cy="112" rx="11" ry="7.500" />
      <ellipse class="cheek" cx="146" cy="112" rx="11" ry="7.500" />
      <g class="eyes">
        <g class="open">
          <ellipse cx="74" cy="92" rx="11" ry="14" /><ellipse cx="126" cy="92" rx="11" ry="14" />
          <circle class="shine" cx="78" cy="87" r="4.500" /><circle class="shine" cx="130" cy="87" r="4.500" />
          <circle class="shine" cx="71" cy="98" r="2.200" /><circle class="shine" cx="123" cy="98" r="2.200" />
        </g>
        <path class="shut" d="M64 84l16 8-16 8M136 84l-16 8 16 8" />
      </g>
      <path class="mouth smile" d="M86 112q14 15 28 0" />
      <ellipse class="mouth shout" cx="100" cy="120" rx="12" ry="14" />
      <path class="mouth worry" d="M84 120q5-7 10 0t10 0 10 0" />
    </g>
    <g clip-path="url(#{id}-inside)">
      <g bind:this={strip}>
        {#each reel as passing, i (i)}<text x="100" y={156 - i * STEP}>{passing}</text>{/each}
      </g>
    </g>
    {#if letter && !reel.length}
      <text class="big" bind:this={big} x="100" y="156">{letter}</text>
    {/if}
  </g></g>
</svg>

<style>
  .sign {
    width: 100%;
    height: 100%;
    overflow: visible;
    stroke: none;
  }
  .track,
  .ring {
    fill: none;
    stroke-width: 7;
    stroke: var(--fill);
  }
  .ring {
    stroke: var(--accent);
    transition: stroke-dashoffset 0.25s linear, stroke 0.4s;
  }
  .nervous .ring {
    stroke: #ff4d66;
  }
  g,
  text {
    transform-box: view-box;
    transform-origin: 50% 50%;
  }
  .body,
  .mover {
    transform-origin: 50% 92%;
  }
  text {
    font: 700 104px Letters, ui-rounded, system-ui, sans-serif;
    text-anchor: middle;
    fill: #fff;
    stroke: none;
  }
  .big {
    transform-origin: 50% 78%;
    filter: drop-shadow(0 5px 0 #a80f2a);
  }
  /* Out of the way of the letter, but still looking at the table. */
  .face {
    transition: transform 0.5s var(--spring);
  }
  .small .face {
    transform: translateY(-50px) scale(0.6);
  }
  .eyes {
    fill: #3a0714;
  }
  .shine {
    fill: #fff;
  }
  .cheek {
    fill: #ffb3bd;
    opacity: 0.75;
  }
  .mouth,
  .shut {
    fill: none;
    stroke: #3a0714;
    stroke-width: 6;
  }
  .shout {
    fill: #3a0714;
    stroke: none;
  }
  .shut,
  .shout,
  .worry,
  .dizzy .open,
  .shouting .smile,
  .nervous .smile {
    display: none;
  }
  .dizzy .shut,
  .shouting .shout,
  .nervous .worry {
    display: block;
  }
  .open {
    transform-origin: 50% 46%;
    animation: blink 4.6s infinite;
  }
  @keyframes blink {
    0%, 93%, 100% { transform: none; }
    96.5% { transform: scaleY(0.08); }
  }
  .calm .mover {
    animation: breathe 2.8s ease-in-out infinite alternate;
  }
  @keyframes breathe {
    from { transform: scale(1.015, 0.985) rotate(-1.5deg); }
    to { transform: scale(0.99, 1.02) rotate(1.5deg); }
  }
  .nervous .mover {
    animation: tremble 0.28s linear infinite;
  }
  .shouting .mover {
    animation: tremble 0.14s linear 7;
  }
  @keyframes tremble {
    0%, 100% { transform: none; }
    25% { transform: translateX(-2.5px) rotate(-1.4deg); }
    75% { transform: translateX(2.5px) rotate(1.4deg); }
  }
</style>
