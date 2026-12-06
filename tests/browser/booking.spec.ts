import { expect, test, type Page } from '@playwright/test'
import { ownerPassword } from '../../playwright.config'

async function createMeetingType(owner: Page, title: string, durationMinutes: string) {
  await owner.getByRole('button', { name: 'Создать тип встречи' }).click()
  await owner.getByLabel('Название').fill(title)
  await owner.getByLabel('Длительность').selectOption(durationMinutes)
  await owner.getByRole('button', { name: 'Сохранить' }).click()
  await expect(owner.getByRole('heading', { name: title })).toBeVisible()
}

async function selectMeetingType(guest: Page, title: string) {
  await guest
    .getByRole('group', { name: 'Тип встречи' })
    .getByRole('button', { name: title })
    .click()
}

async function enterContact(guest: Page, name: string, email: string) {
  await guest.getByRole('textbox', { name: 'Имя' }).fill(name)
  await guest.getByRole('textbox', { name: 'Email' }).fill(email)
}

async function submitBooking(guest: Page) {
  const [response] = await Promise.all([
    guest.waitForResponse(
      (response) =>
        new URL(response.url()).pathname === '/api/bookings' &&
        response.request().method() === 'POST',
    ),
    guest.getByRole('button', { name: 'Подтвердить запись' }).click(),
  ])
  return response
}

test('гость подтверждает встречу и выбирает новое время после частичного пересечения', async ({
  page: owner,
  browser,
}) => {
  const app = `http://127.0.0.1:${process.env.OKOSHKO_TEST_PORT}`
  await owner.goto(`${app}/kiriyk/manage`)
  await owner.getByLabel('Пароль').fill(ownerPassword)
  await owner.getByRole('button', { name: 'Войти' }).click()
  await owner.getByRole('button', { name: 'Настроить длительности' }).click()
  await owner.getByRole('button', { name: 'Добавить длительность' }).click()
  await owner.getByRole('spinbutton', { name: 'Длительность 5, мин' }).fill('720')
  await owner.getByRole('button', { name: 'Сохранить' }).click()
  await createMeetingType(owner, 'Длинная встреча', '60')
  await createMeetingType(owner, 'Короткая встреча', '30')
  await createMeetingType(owner, 'На весь день', '720')

  const guest = await browser.newPage({ viewport: { width: 1440, height: 900 } })
  const otherGuest = await browser.newPage({ viewport: { width: 375, height: 812 } })

  try {
    await guest.goto(`${app}/kiriyk`)
    await selectMeetingType(guest, 'Длинная встреча')
    const days = guest.getByRole('button', { name: /есть свободное время/ })
    await expect(days).toHaveCount(14)
    const day = days.nth(1)
    const dayName = (await day.getAttribute('aria-label'))!
    await day.click()
    await selectMeetingType(guest, 'Короткая встреча')
    await expect(guest.getByRole('button', { name: dayName, pressed: true })).toBeVisible()
    await expect(guest.getByRole('button', { name: '19:30', exact: true })).toBeVisible()
    await selectMeetingType(guest, 'Длинная встреча')
    await guest.getByRole('button', { name: '10:00', exact: true }).click()
    await enterContact(guest, 'Первый Гость', 'first@example.com')
    await guest.getByRole('button', { name: 'Изменить время' }).click()
    const previousStart = guest.getByRole('button', { name: '10:00', exact: true, pressed: true })
    await previousStart.click()
    await expect(guest.getByRole('textbox', { name: 'Имя' })).toHaveValue('Первый Гость')
    await expect(guest.getByRole('textbox', { name: 'Email' })).toHaveValue('first@example.com')

    await otherGuest.goto(`${app}/kiriyk`)
    await selectMeetingType(otherGuest, 'Короткая встреча')
    await otherGuest.getByRole('button', { name: dayName, exact: true }).click()
    await otherGuest.getByRole('button', { name: '10:30', exact: true }).click()
    await enterContact(otherGuest, 'Второй Гость', 'second@example.com')

    expect((await submitBooking(guest)).status()).toBe(201)
    await expect(guest.getByRole('heading', { name: 'Вы записаны' })).toBeVisible()

    const conflict = await submitBooking(otherGuest)
    expect(conflict.status()).toBe(409)
    expect(await conflict.json()).toEqual({ errors: [{ field: 'startsAt', code: 'slot_taken' }] })
    await expect(otherGuest.getByRole('alert')).toHaveText('Это время уже занято. Выберите другое')
    await expect(otherGuest.getByRole('heading', { name: 'Выберите дату и время' })).toBeFocused()

    const available = otherGuest.getByRole('button', { name: '11:00', exact: true })
    await expect(available).toBeVisible()
    await expect(otherGuest.getByRole('button', { name: '10:30', exact: true })).toHaveCount(0)
    await available.click()
    await expect(otherGuest.getByRole('textbox', { name: 'Имя' })).toHaveValue('Второй Гость')
    await expect(otherGuest.getByRole('textbox', { name: 'Email' })).toHaveValue(
      'second@example.com',
    )
    expect((await submitBooking(otherGuest)).status()).toBe(201)
    await expect(otherGuest.getByRole('heading', { name: 'Вы записаны' })).toBeVisible()

    await guest.reload()
    await guest.getByRole('button', { name: dayName, exact: true }).click()
    await selectMeetingType(guest, 'На весь день')
    await expect(guest.getByText('На эту дату нет свободного времени.')).toBeVisible()
    await guest.getByRole('button', { name: 'Следующий доступный день' }).click()
    await expect(guest.getByRole('button', { name: '08:00', exact: true })).toBeVisible()

    await owner.getByRole('button', { name: 'Предстоящие встречи' }).click()
    const bookings = owner.locator('.upcoming-bookings').getByRole('listitem')
    await expect(bookings).toHaveCount(2)
    await expect(bookings.nth(0)).toContainText('Длинная встреча')
    await expect(bookings.nth(0)).toContainText('first@example.com')
    await expect(bookings.nth(1)).toContainText('Короткая встреча')
    await expect(bookings.nth(1)).toContainText('second@example.com')
  } finally {
    await Promise.all([guest.close(), otherGuest.close()])
  }
})
