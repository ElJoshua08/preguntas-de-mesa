import { chime } from '../lib/device'
import { preferences } from '../lib/preferences.svelte'

export const LETTERS = [...'ABCDEFGHIJKLMNÑOPQRSTUVWXYZ']
export const HARD = [...'ÑKWXY']
export const TIMES = [0, 60, 90, 120]
export const CLASSIC = ['Nombre', 'Apellido', 'Ciudad o país', 'Animal', 'Comida', 'Color', 'Objeto']
export const CATEGORIES = [
  ...CLASSIC,
  'Profesión',
  'Marca',
  'Película o serie',
  'Famoso',
  'Fruta o verdura',
  'Parte del cuerpo',
  'Deporte',
  'Canción o grupo',
  'Prenda de ropa',
  'Videojuego',
  'Algo que hay en una fiesta',
  'Excusa para llegar tarde',
  'Motivo de ruptura',
]
const DRAWN_CATEGORIES = 7
const HURRY_SECONDS = 10
const KEY = 'stop'

interface Saved {
  used: string[]
  categories: string[]
  seconds: number
  letter: string
}

export type Phase = 'waiting' | 'drawing' | 'playing' | 'over'

const random = (below: number): number => {
  const limit = Math.floor(2 ** 32 / below) * below
  const value = new Uint32Array(1)
  do crypto.getRandomValues(value)
  while (value[0]! >= limit)
  return value[0]! % below
}
const toggled = (list: string[], item: string) => (list.includes(item) ? list.filter((i) => i !== item) : [...list, item])

/** A game of Stop: which letters are left, what to write about and how long there is. */
export class Round {
  used = $state<string[]>([...HARD])
  categories = $state<string[]>([...CLASSIC])
  seconds = $state(0)
  letter = $state('')
  phase = $state<Phase>('waiting')
  remaining = $state(0)
  /** From 1, just started, to 0. */
  left = $state(1)
  readonly letters = $derived(LETTERS.filter((l) => !this.used.includes(l)))
  readonly timed = $derived(this.phase === 'playing' && this.seconds > 0)
  readonly hurry = $derived(this.timed && this.remaining <= HURRY_SECONDS)
  #clock: ReturnType<typeof setInterval> | undefined

  constructor() {
    try {
      const saved = JSON.parse(localStorage.getItem(KEY) ?? 'null') as Partial<Saved> | null
      const known = (list: string[] | undefined, all: string[]) => list?.filter((i) => all.includes(i))
      this.used = known(saved?.used, LETTERS) ?? this.used
      this.categories = known(saved?.categories, CATEGORIES) ?? this.categories
      this.seconds = TIMES.find((t) => t === saved?.seconds) ?? 0
      this.letter = LETTERS.find((l) => l === saved?.letter) ?? ''
      if (this.letter) this.phase = 'over'
    } catch {
      // Defaults are fine.
    }
  }
  #save() {
    const { used, categories, seconds, letter } = this
    try {
      localStorage.setItem(KEY, JSON.stringify({ used, categories, seconds, letter } satisfies Saved))
    } catch {
      // Private browsing.
    }
  }

  /** The next letter and the ones that go by before it, or null if there are none left. */
  draw(passing: number): { letter: string; before: string[] } | null {
    if (this.phase === 'drawing' || !this.letters.length) return null
    this.halt()
    this.left = 1
    const pool = this.letters
    const letter = pool[random(pool.length)]!
    const before: string[] = []
    while (before.length < passing) {
      const choices = LETTERS.filter((l) => l !== before.at(-1) && (before.length < passing - 1 || l !== letter))
      before.push(choices[random(choices.length)]!)
    }
    this.phase = 'drawing'
    // Spent from now on, so closing the app halfway does not bring it back.
    this.used = [...this.used, letter]
    this.letter = letter
    this.#save()
    return { letter, before }
  }
  play() {
    this.phase = 'playing'
    if (this.seconds) this.#start()
  }
  #start() {
    this.halt()
    const end = Date.now() + this.seconds * 1000
    const tick = () => {
      const ms = Math.max(0, end - Date.now())
      this.remaining = Math.ceil(ms / 1000)
      this.left = ms / this.seconds / 1000
      if (ms === 0) this.finish()
    }
    tick()
    this.#clock = setInterval(tick, 200)
  }
  /** Time is up, or someone has filled everything in. */
  finish() {
    this.halt()
    this.phase = 'over'
    if (!preferences.muted) chime()
  }
  halt() {
    clearInterval(this.#clock)
  }

  toggleLetter(letter: string) {
    this.used = toggled(this.used, letter)
    this.#save()
  }
  removeHard() {
    this.used = [...new Set([...this.used, ...HARD])]
    this.#save()
  }
  reset() {
    this.halt()
    this.used = []
    this.letter = ''
    this.left = 1
    this.phase = 'waiting'
    this.#save()
  }
  toggleCategory(category: string) {
    // In the order of the list, which is how people copy them onto paper.
    const chosen = toggled(this.categories, category)
    this.categories = CATEGORIES.filter((c) => chosen.includes(c))
    this.#save()
  }
  classicCategories() {
    this.categories = [...CLASSIC]
    this.#save()
  }
  drawCategories() {
    const pool = [...CATEGORIES]
    this.categories = Array.from({ length: DRAWN_CATEGORIES }, () => pool.splice(random(pool.length), 1)[0]!)
    this.#save()
  }
  setTime(seconds: number) {
    this.seconds = seconds
    if (this.phase === 'playing') {
      this.halt()
      this.left = 1
      if (seconds) this.#start()
    }
    this.#save()
  }
}
