import type { Category } from './types'

const reduced = matchMedia('(prefers-reduced-motion: reduce)')
export const calm = (): boolean => reduced.matches

export const SPRING =
  getComputedStyle(document.documentElement).getPropertyValue('--spring').trim() || 'ease-out'
export const OUT = 'cubic-bezier(.2,.9,.3,1)'

interface Options extends Omit<KeyframeAnimationOptions, 'fill'> {
  duration: number
  delay?: number
  /** Hold the last frame. Without it, inline transforms are free again once the animation ends. */
  keep?: boolean
}

/** Resolves when it ends, or shortly after it should have: a hidden page never finishes animations. */
export function animate(element: Element, frames: Keyframe[], { keep, ...options }: Options): Promise<void> {
  const timing: KeyframeAnimationOptions = {
    ...options,
    fill: keep ? 'both' : 'backwards',
    duration: calm() ? 1 : options.duration,
    delay: calm() ? 0 : (options.delay ?? 0),
  }
  let animation: Animation
  try {
    animation = element.animate(frames, timing)
  } catch {
    // The WebView does not know linear().
    animation = element.animate(frames, { ...timing, easing: 'ease-out' })
  }
  const limit = Number(timing.duration) + Number(timing.delay) + 250
  return new Promise((resolve) => {
    const timer = setTimeout(resolve, limit)
    const end = () => {
      clearTimeout(timer)
      resolve()
    }
    animation.onfinish = end
    animation.oncancel = end
  })
}

/** Writes a text letter by letter. Words stay whole when it wraps. */
export function letters(element: HTMLElement, text: string): void {
  const spans: HTMLElement[] = []
  element.setAttribute('aria-label', text)
  element.replaceChildren(
    ...text.split(' ').flatMap((word, i) => {
      const whole = document.createElement('span')
      whole.style.cssText = 'display:inline-block;white-space:nowrap'
      for (const letter of word) {
        const span = document.createElement('span')
        span.style.display = 'inline-block'
        span.textContent = letter
        whole.append(span)
        spans.push(span)
      }
      return i ? [' ', whole] : [whole]
    }),
  )
  spans.forEach((span, i) =>
    animate(
      span,
      [
        { opacity: 0, transform: 'translateY(60%) rotate(9deg)' },
        { opacity: 1, transform: 'none' },
      ],
      { duration: 620, delay: i * 28, easing: SPRING },
    ),
  )
}

export function rise(node: HTMLElement): void {
  void animate(node, [{ opacity: 0, transform: 'translateY(24px)' }, { opacity: 1, transform: 'none' }], { duration: 420, easing: OUT })
}

export const tileOf = (category: Category): HTMLElement | null =>
  document.querySelector(`[data-tile="${category}"]`)
export const pipOf = (category: Category): HTMLElement | null =>
  document.querySelector(`[data-pip="${category}"]`)

const stage = (): HTMLElement => document.getElementById('app') ?? document.body

export function centerOf(element: Element): [number, number] {
  const a = stage().getBoundingClientRect()
  const b = element.getBoundingClientRect()
  return [b.left - a.left + b.width / 2, b.top - a.top + b.height / 2]
}

/** The clip that leaves only a tile's place visible, for the card to grow from and go back to. */
export function clipOf(category: Category): string {
  const tile = tileOf(category)
  return tile ? clipAround(tile.getBoundingClientRect()) : 'inset(45% 45% 45% 45% round 28px)'
}
export function clipAround(r: DOMRect): string {
  const a = stage().getBoundingClientRect()
  return `inset(${r.top - a.top}px ${a.right - r.right}px ${a.bottom - r.bottom}px ${r.left - a.left}px round 28px)`
}
export const FULL_CLIP = 'inset(0px 0px 0px 0px round 0px)'

function bit(css: string): HTMLElement {
  const element = document.createElement('i')
  element.className = 'bit'
  element.style.cssText = css
  stage().append(element)
  return element
}

export function confetti(x: number, y: number, count: number, colors: string[]): void {
  if (calm()) return
  for (let i = 0; i < count; i++) {
    const angle = -Math.PI / 2 + (Math.random() - 0.5) * 2.6
    const speed = 110 + Math.random() * 230
    const size = 7 + Math.random() * 9
    const dx = Math.cos(angle) * speed
    const dy = Math.sin(angle) * speed
    const turn = Math.random() * 900 - 450
    const piece = bit(
      `width:${size}px;height:${size * (0.5 + Math.random())}px;border-radius:${Math.random() < 0.4 ? '50%' : '3px'};background:${colors[i % colors.length]}`,
    )
    void animate(
      piece,
      [
        { transform: `translate(${x}px,${y}px) scale(.3)`, easing: 'cubic-bezier(.1,.8,.4,1)' },
        { transform: `translate(${x + dx}px,${y + dy}px) rotate(${turn / 2}deg)`, offset: 0.4, easing: 'cubic-bezier(.5,0,.9,.6)' },
        { transform: `translate(${x + dx * 1.35}px,${y + dy + 520}px) rotate(${turn}deg)`, opacity: 0.9 },
      ],
      { duration: 1300 + Math.random() * 700, keep: true },
    ).then(() => piece.remove())
  }
}

/** The wedge leaves its tile, flies to its slot and lands with a bounce. */
export async function flyWedge(category: Category, color: string): Promise<void> {
  const tile = tileOf(category)
  const pip = pipOf(category)
  if (!tile || !pip || calm()) return
  const [x, y] = centerOf(tile)
  const [u, v] = centerOf(pip)
  void animate(pip, [{ transform: 'scale(0)' }, { transform: 'scale(1,1.35)' }], { duration: 700, delay: 700, easing: SPRING })
  const wedge = bit(
    `width:56px;height:56px;margin:-28px;border-radius:20px;background:${color};box-shadow:0 8px 24px #0004`,
  )
  await animate(
    wedge,
    [
      { transform: `translate(${x}px,${y}px) scale(.4)`, easing: 'ease-out' },
      { transform: `translate(${(x + u) / 2 + 50}px,${(y + v) / 2}px) scale(1.5) rotate(160deg)`, offset: 0.5, easing: 'ease-in' },
      { transform: `translate(${u}px,${v}px) scale(.3,.2) rotate(360deg)` },
    ],
    { duration: 760, keep: true },
  )
  wedge.remove()
}
