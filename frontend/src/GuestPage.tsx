import { useState } from 'react'
import type { BookingPage } from './api/generated'
import { Profile, Wordmark } from './Brand'
import { BookingCalendar } from './BookingCalendar'
import type { CalendarSelection } from './BookingCalendar'
import { GuestFrame } from './GuestFrame'

export function GuestPage({ page }: { page: BookingPage }) {
  const [selectedId, setSelectedId] = useState(page.meetingTypes[0]?.id)
  const [calendar, setCalendar] = useState<CalendarSelection>({ date: null, week: 0 })
  const selected = page.meetingTypes.find((type) => type.id === selectedId)

  return (
    <main className="guest">
      <GuestFrame>
        <header className="guest-header">
          <Wordmark />
          <Profile owner={page.owner} />
        </header>
        <section className="guest-intro">
          <h1>Запись на встречу</h1>
          {page.owner.bio && <p className="profile-bio">{page.owner.bio}</p>}
          {page.meetingTypes.length === 0 ? (
            <p className="muted">Пока нет доступных типов встреч.</p>
          ) : (
            <>
              <div className="guest-types" role="group" aria-label="Тип встречи">
                {page.meetingTypes.map((type) => (
                  <button
                    className="guest-type"
                    type="button"
                    key={type.id}
                    aria-pressed={type.id === selectedId}
                    onClick={() => setSelectedId(type.id)}
                  >
                    <span>{type.title}</span>
                    <span className="duration">{type.durationMinutes} мин</span>
                  </button>
                ))}
              </div>
              {selected?.description && <p className="type-description">{selected.description}</p>}
            </>
          )}
        </section>
        {selected && (
          <BookingCalendar
            key={selected.id}
            meetingTypeId={selected.id}
            selection={calendar}
            onChange={setCalendar}
          />
        )}
      </GuestFrame>
    </main>
  )
}
