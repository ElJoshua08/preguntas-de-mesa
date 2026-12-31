import { expect, test } from '@playwright/test'
import { createRoom, start } from './table'

test('the menu rises from the bottom without jumping', async ({ page }) => {
  await createRoom(page, ['Ana', 'Leo'])
  await start(page)
  const tops = await page.evaluate(async () => {
    document.querySelector<HTMLElement>('[aria-label="Menú de la partida"]')?.click()
    const seen: number[] = []
    const frame = () => new Promise(requestAnimationFrame)
    let rise: Animation | undefined
    for (let i = 0; i < 100 && !rise; i++) {
      await frame()
      rise = document.querySelector('dialog .panel')?.getAnimations()[0]
    }
    if (!rise) return seen
    // Stepped by hand: a slow machine would only paint a couple of frames.
    rise.pause()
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
