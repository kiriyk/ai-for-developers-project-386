import { useEffect, useState } from 'react'
import { hasStatus, manage } from './api/client'
import type { UpcomingBooking } from './api/generated'
import { meetingDate, meetingTime } from './meetingTime'

export function UpcomingBookings({
  slug,
  onUnauthorized,
}: {
  slug: string
  onUnauthorized: () => void
}) {
  const [result, setResult] = useState<UpcomingBooking[] | 'error' | null>(null)

  useEffect(() => {
    const controller = new AbortController()

    async function load() {
      try {
        const bookings = await manage.manageListBookings({ slug }, { signal: controller.signal })
        if (!controller.signal.aborted) setResult(bookings)
      } catch (error) {
        if (controller.signal.aborted) return
        if (hasStatus(error, 401)) onUnauthorized()
        else setResult('error')
      }
    }

    void load()
    return () => controller.abort()
  }, [slug, onUnauthorized])

  return (
    <>
      <div className="calendar-heading">
        <h2>Предстоящие встречи</h2>
        <span>По Москве</span>
      </div>
      {result === null ? (
        <p role="status">Загружаем встречи…</p>
      ) : result === 'error' ? (
        <p role="alert">Не удалось загрузить встречи.</p>
      ) : result.length === 0 ? (
        <p className="muted">У вас пока нет предстоящих встреч.</p>
      ) : (
        <ul className="upcoming-bookings">
          {result.map(({ id, startsAt, meetingTypeTitle, name, email }) => {
            const start = new Date(startsAt)
            return (
              <li key={id}>
                <time dateTime={startsAt}>
                  {meetingTime.format(start)}
                  <small>{meetingDate.format(start)}</small>
                </time>
                <div>
                  <h3>{meetingTypeTitle}</h3>
                  <p>{name}</p>
                  <p className="muted">{email}</p>
                </div>
              </li>
            )
          })}
        </ul>
      )}
    </>
  )
}
