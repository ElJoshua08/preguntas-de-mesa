import { MediaQuery } from 'svelte/reactivity'
import { darkBars } from './device'
import { preferences } from './preferences.svelte'

const system = new MediaQuery('(prefers-color-scheme: dark)')

/** Reactive: follows the preference, and the system while it is on automatic. */
export const isDark = (): boolean => (preferences.theme === 'auto' ? system.current : preferences.theme === 'dark')

export function paintTheme(dark: boolean): void {
  document.documentElement.dataset.theme = dark ? 'dark' : 'light'
  const color = getComputedStyle(document.documentElement).getPropertyValue('--bg').trim()
  document.querySelector('meta[name="theme-color"]')?.setAttribute('content', color)
  darkBars(dark)
}
