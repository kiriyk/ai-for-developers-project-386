import { useState } from 'react'
import type { BookingPage } from './api/generated'
import { Profile, Wordmark } from './Brand'
import { BookingCalendar } from './BookingCalendar'
import type { CalendarSelection } from './BookingCalendar'
import { BookingConfirmation, BookingForm } from './BookingForm'
import type { GuestContact } from './BookingForm'
import { GuestFrame } from './GuestFrame'

export function GuestPage({ page }: { page: BookingPage }) {
  const [selectedId, setSelectedId] = useState(page.meetingTypes[0]?.id)
  const [calendar, setCalendar] = useState<CalendarSelection>({ date: null, week: 0 })
  const [step, setStep] = useState<'calendar' | 'form' | 'confirmed'>('calendar')
  const [selectedStart, setSelectedStart] = useState<string | null>(null)
  const [contact, setContact] = useState<GuestContact>({ name: '', email: '' })
  const [notice, setNotice] = useState('')
  const [pending, setPending] = useState(false)
  const selected = page.meetingTypes.find((type) => type.id === selectedId)

  function chooseStart(start: string) {
    setSelectedStart(start)
    setNotice('')
    setStep('form')
  }

  function showAvailability(reason: 'taken' | 'stale') {
    setSelectedStart(null)
    if (reason === 'stale') {
      setCalendar({ date: null, week: 0 })
      setNotice('Этот день больше недоступен. Выберите другое время.')
    } else {
      setCalendar((current) => ({ ...current, week: null }))
      setNotice('Это время уже занято. Выберите другое')
    }
    setStep('calendar')
  }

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
            step !== 'confirmed' && (
              <>
                <div className="guest-types" role="group" aria-label="Тип встречи">
                  {page.meetingTypes.map((type) => (
                    <button
                      className="guest-type"
                      type="button"
                      key={type.id}
                      aria-pressed={type.id === selectedId}
                      disabled={pending}
                      onClick={() => {
                        if (type.id === selectedId) return
                        setSelectedId(type.id)
                        setSelectedStart(null)
                        setNotice('')
                        setStep('calendar')
                      }}
                    >
                      <span>{type.title}</span>
                      <span className="duration">{type.durationMinutes} мин</span>
                    </button>
                  ))}
                </div>
                {selected?.description && (
                  <p className="type-description">{selected.description}</p>
                )}
              </>
            )
          )}
        </section>
        {selected && step === 'calendar' && (
          <BookingCalendar
            key={selected.id}
            meetingTypeId={selected.id}
            selection={calendar}
            onChange={(selection) => {
              if (selection.date !== calendar.date) setSelectedStart(null)
              setCalendar(selection)
            }}
            selectedStart={selectedStart}
            onChooseStart={chooseStart}
            notice={notice}
          />
        )}
        {selected && selectedStart && step === 'form' && (
          <BookingForm
            meeting={selected}
            startsAt={selectedStart}
            contact={contact}
            pending={pending}
            onPendingChange={setPending}
            onChange={setContact}
            onBack={() => setStep('calendar')}
            onBooked={() => setStep('confirmed')}
            onUnavailable={showAvailability}
          />
        )}
        {selected && selectedStart && step === 'confirmed' && (
          <BookingConfirmation meeting={selected} startsAt={selectedStart} />
        )}
      </GuestFrame>
    </main>
  )
}
