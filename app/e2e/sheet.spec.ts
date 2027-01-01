import { expect, test } from '@playwright/test'
import { createRoom, start } from './table'

test('the menu rises from the bottom without jumping', async ({ page }) => {
  await createRoom(page, ['Ana', 'Leo'])
  await start(page)
  const tops = await page.evaluate(async () => {
    const seen: number[] = []
    const frame = () => new Promise(requestAnimationFrame)
    // Caught as it is made and stepped by hand: on a slow machine it could be over before the next frame.
    let rise: Animation | undefined
    const original = Element.prototype.animate
    Element.prototype.animate = function (...args) {
      const animation = original.apply(this, args)
      if (this.matches('dialog .panel')) {
        rise = animation
        animation.pause()
      }
      return animation
    }
    document.querySelector<HTMLElement>('[aria-label="Menú de la partida"]')?.click()
    for (let i = 0; i < 100 && !rise; i++) await frame()
    Element.prototype.animate = original
    if (!rise) return seen
    for (let at = 0; at < 380; at += 20) {
      rise.currentTime = at
      await frame()
      seen.push(document.querySelector('dialog .panel')!.getBoundingClientRect().top)
    }
    rise.finish()
    await frame()
    seen.push(document.querySelector('dialog .panel')!.getBoundingClientRect().top)
    return seen
  })
  const resting = tops.at(-1)!
  expect(tops.length).toBeGreaterThan(5)
  expect(Math.min(...tops)).toBeGreaterThanOrEqual(resting - 1)
  expect(tops).toEqual([...tops].sort((a, b) => b - a))
})

test('the theme can be chosen, and it is remembered', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'dark' })
  await page.goto('/')
  const theme = page.locator('html')
  await expect(theme).toHaveAttribute('data-theme', 'dark')
  await page.getByRole('button', { name: 'Poner el modo claro' }).click()
  await expect(theme).toHaveAttribute('data-theme', 'light')
  await page.reload()
  await expect(theme).toHaveAttribute('data-theme', 'light')
  await createRoom(page, ['Ana', 'Leo'])
  await start(page)
  await page.getByRole('button', { name: 'Menú de la partida' }).click()
  await page.getByRole('button', { name: 'Automático' }).click()
  await expect(theme).toHaveAttribute('data-theme', 'dark')
  await page.emulateMedia({ colorScheme: 'light' })
  await expect(theme).toHaveAttribute('data-theme', 'light')
})
