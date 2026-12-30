import { type Browser, type Locator, type Page, expect } from '@playwright/test'

export async function createRoom(page: Page, names: string[]): Promise<string> {
  await page.goto('/')
  const inputs = page.getByRole('textbox', { name: /Nombre del jugador/ })
  while ((await inputs.count()) > names.length) {
    await page.getByRole('button', { name: /Mover o quitar/ }).last().click()
    await page.getByRole('button', { name: 'Quitar', exact: true }).click()
  }
  for (const [i, name] of names.entries()) await inputs.nth(i).fill(name)
  await page.getByRole('button', { name: 'Crear la sala' }).click()
  await expect(page.getByRole('img', { name: /Código QR/ })).toBeVisible()
  return (await page.locator('h1 span').innerText()).trim()
}

export async function start(page: Page): Promise<void> {
  await page.getByRole('button', { name: 'Empezar' }).click()
  await expect(page.locator('[data-tile]').first()).toBeEnabled()
  await page.waitForTimeout(1000)
}

export async function guest(browser: Browser, code: string): Promise<Page> {
  const context = await browser.newContext()
  const page = await context.newPage()
  await page.goto(`/j/${code}`)
  return page
}

export const turnOf = (page: Page): Locator => page.locator('header h1')

async function press(page: Page, target: Locator, ms: number): Promise<void> {
  const box = (await target.boundingBox())!
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
  await page.mouse.down()
  await page.waitForTimeout(ms)
  await page.mouse.up()
}

export async function pick(page: Page, category: string, held = false): Promise<void> {
  await expect(page.locator(`[data-tile="${category}"]`)).toBeEnabled()
  await press(page, page.locator(`[data-tile="${category}"]`), held ? 650 : 40)
  await expect(page.locator('.card')).toBeVisible()
  await page.waitForTimeout(700)
}

export async function reveal(page: Page): Promise<void> {
  await press(page, page.getByRole('button', { name: /Mantén para ver/ }), 700)
  await expect(page.locator('.answer')).toBeVisible()
}

export async function judge(page: Page, correct: boolean): Promise<void> {
  await page.getByRole('button', { name: correct ? 'Acertó' : 'Falló', exact: true }).click()
  await expect(page.locator('.card')).toHaveCount(0)
}

export async function drag(page: Page, from: Locator, dx: number, dy: number): Promise<void> {
  const box = (await from.boundingBox())!
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2]
  await page.mouse.move(x, y)
  await page.mouse.down()
  for (let i = 1; i <= 10; i++) await page.mouse.move(x + (dx * i) / 10, y + (dy * i) / 10)
}
