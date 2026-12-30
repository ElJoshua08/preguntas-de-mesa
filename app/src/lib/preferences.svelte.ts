import { invoke } from '@tauri-apps/api/core'
import { native } from './device'

interface Saved {
  muted: boolean
  /** Where the rooms for several phones are. In a browser, the page's own server. */
  server: string
}

const KEY = 'preferences'

class Preferences {
  muted = $state(false)
  server = $state<string>(import.meta.env.VITE_ROOM_SERVER ?? '')

  async load(): Promise<void> {
    try {
      const saved = native
        ? await invoke<Partial<Saved> | null>('load_preferences')
        : (JSON.parse(localStorage.getItem(KEY) ?? 'null') as Partial<Saved> | null)
      this.muted = saved?.muted ?? this.muted
      this.server = saved?.server || this.server
    } catch {
      // Defaults are fine.
    }
  }

  save(): void {
    const preferences: Saved = { muted: this.muted, server: this.server }
    try {
      if (native) void invoke('save_preferences', { preferences }).catch(() => {})
      else localStorage.setItem(KEY, JSON.stringify(preferences))
    } catch {
      // Private browsing.
    }
  }
}

export const preferences = new Preferences()
