import { addPluginListener, invoke, isTauri } from '@tauri-apps/api/core'
import { impactFeedback, selectionFeedback } from '@tauri-apps/plugin-haptics'

export const native = isTauri()

type Buzz = 'tick' | 'tap' | 'hit' | 'miss'
const PATTERNS: Record<Buzz, number | number[]> = { tick: 6, tap: 14, hit: [10, 50, 18], miss: 30 }

/** Always comes with something to see: on cheap phones it may not be felt at all. */
export function buzz(kind: Buzz): void {
  if (!native) {
    navigator.vibrate?.(PATTERNS[kind])
    return
  }
  const done =
    kind === 'tick' ? selectionFeedback() : impactFeedback(kind === 'tap' ? 'light' : kind === 'hit' ? 'medium' : 'heavy')
  done.catch(() => {})
}

let wakeLock: WakeLockSentinel | null = null
let wantsScreenOn = false

export async function keepScreenOn(on: boolean): Promise<void> {
  wantsScreenOn = on
  try {
    if (native) return await invoke('plugin:table|keep_screen_on', { on })
    if (!on) {
      await wakeLock?.release()
      wakeLock = null
    } else if (!document.hidden) {
      wakeLock = (await navigator.wakeLock?.request('screen')) ?? null
    }
  } catch {
    // Some browsers refuse on low battery. The game goes on.
  }
}
// Browsers drop the lock whenever the page is hidden.
document.addEventListener('visibilitychange', () => {
  if (!native && wantsScreenOn && !document.hidden) void keepScreenOn(true)
})

/** Android draws its clock and icons over the app, so they have to contrast with it. */
export function darkBars(dark: boolean): void {
  if (native) void invoke('plugin:table|dark_bars', { dark }).catch(() => {})
}

export type VoiceStatus = 'ready' | 'no_spanish' | 'unavailable'

interface Reading {
  id: number
  /** The voice about to read may not report its words. */
  untimed: () => void
  /** Position in the text of the word being said. */
  word: (position: number) => void
  end: () => void
}

let current: Reading | null = null
let nextId = 1

function finish(id: number): void {
  if (current?.id !== id) return
  const { end } = current
  current = null
  end()
}

let context: AudioContext | null = null
let sound: { source: AudioBufferSourceNode; ticks: number } | null = null

function stopSound(): void {
  if (!sound) return
  clearInterval(sound.ticks)
  sound.source.onended = null
  sound.source.stop()
  sound = null
}

/** Two notes that carry across a table: pencils down. */
export function chime(): void {
  try {
    context ??= new AudioContext()
    void context.resume()
    ;[784, 1047].forEach((pitch, i) => {
      const at = context!.currentTime + i * 0.17
      const note = context!.createOscillator()
      const volume = context!.createGain()
      note.type = 'triangle'
      note.frequency.value = pitch
      volume.gain.setValueAtTime(0.6, at)
      volume.gain.exponentialRampToValueAtTime(0.001, at + 0.7)
      note.connect(volume).connect(context!.destination)
      note.start(at)
      note.stop(at + 0.7)
    })
  } catch {
    // The phone also shakes, and the screen says it.
  }
}

let ownVoice: Promise<boolean> | null = null
const startOwnVoice = (): Promise<boolean> => (ownVoice ??= invoke<boolean>('voice_ready').catch(() => false))

/** Reads with the voice the app carries inside. False if it could not. */
async function sayWithOwnVoice(id: number, text: string): Promise<boolean> {
  let data: ArrayBuffer
  try {
    data = await invoke<ArrayBuffer>('say', { id, text })
  } catch {
    return false
  }
  if (current?.id !== id) return true
  const head = new DataView(data)
  const count = head.getUint32(4, true)
  const starts = Array.from({ length: count }, (_, i) => head.getFloat32(8 + i * 4, true))
  const samples = new Int16Array(data, 8 + count * 4)
  try {
    context ??= new AudioContext()
    if (context.state === 'suspended') await context.resume()
  } catch {
    return false
  }
  if (current?.id !== id) return true
  const buffer = context.createBuffer(1, samples.length, head.getUint32(0, true))
  buffer.copyToChannel(Float32Array.from(samples, (s) => s / 32768), 0)
  const source = context.createBufferSource()
  source.buffer = buffer
  source.connect(context.destination)

  let position = 0
  const words = text.split(' ').map((word, i) => {
    const at = position
    position += word.length + 1
    return { at, start: starts[i] ?? 0 }
  })
  const started = context.currentTime + (context.outputLatency || 0)
  let next = 0
  const tick = () => {
    const elapsed = source.context.currentTime - started
    for (let word = words[next]; word && word.start <= elapsed; word = words[++next]) current?.word(word.at)
  }
  stopSound()
  sound = { source, ticks: window.setInterval(tick, 30) }
  source.onended = () => {
    stopSound()
    finish(id)
  }
  source.start()
  return true
}
// Leaving the app silences it, like the system voice.
document.addEventListener('visibilitychange', () => {
  if (native && document.hidden && sound) {
    stopSound()
    if (current) finish(current.id)
  }
})

let nativeVoice: Promise<VoiceStatus> | null = null
function startNativeVoice(): Promise<VoiceStatus> {
  interface Progress {
    id: number
    position: number
  }
  nativeVoice ??= (async () => {
    try {
      await addPluginListener<Progress>('table', 'word', ({ id, position }) => {
        if (current?.id === id) current.word(position)
      })
      await addPluginListener<Progress>('table', 'done', ({ id }) => finish(id))
      await addPluginListener<Progress>('table', 'failed', ({ id }) => finish(id))
      return (await invoke<{ status: VoiceStatus }>('plugin:table|voice_status')).status
    } catch {
      return 'unavailable'
    }
  })()
  return nativeVoice
}

export async function voiceStatus(): Promise<VoiceStatus> {
  if (native) return (await startOwnVoice()) ? 'ready' : startNativeVoice()
  return 'speechSynthesis' in window ? 'ready' : 'unavailable'
}

export function hush(): void {
  current = null
  stopSound()
  if (native) {
    void invoke('hush').catch(() => {})
    void invoke('plugin:table|hush').catch(() => {})
  } else window.speechSynthesis?.cancel()
}

export async function speak(text: string, on: Partial<Omit<Reading, 'id'>> = {}): Promise<void> {
  const id = nextId++
  current = { id, untimed: on.untimed ?? (() => {}), word: on.word ?? (() => {}), end: on.end ?? (() => {}) }
  stopSound()
  if (native) {
    if ((await startOwnVoice()) && (await sayWithOwnVoice(id, text))) return
    if (current?.id !== id) return
    current.untimed()
    if ((await startNativeVoice()) !== 'ready') return finish(id)
    if (current?.id !== id) return
    const { spoken } = await invoke<{ spoken: boolean }>('plugin:table|speak', { id, text, rate: 1 }).catch(() => ({ spoken: false }))
    if (!spoken) finish(id)
    return
  }
  current.untimed()
  if (!('speechSynthesis' in window)) return finish(id)
  speechSynthesis.cancel()
  const utterance = new SpeechSynthesisUtterance(text)
  const voice = speechSynthesis.getVoices().find((v) => /^es[-_]ES/i.test(v.lang))
  utterance.lang = 'es-ES'
  if (voice) utterance.voice = voice
  utterance.onboundary = (e) => {
    if (current?.id === id) current.word(e.charIndex)
  }
  utterance.onend = utterance.onerror = () => finish(id)
  speechSynthesis.speak(utterance)
}
