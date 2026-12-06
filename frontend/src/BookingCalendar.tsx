import { useEffect, useRef, useState } from 'react'
import { booking } from './api/client'
import type { SlotDay } from './api/generated'

const monthFormat = new Intl.DateTimeFormat('ru-RU', {
  month: 'long',
  year: 'numeric',
  timeZone: 'UTC',
})
const dateFormat = new Intl.DateTimeFormat('ru-RU', {
  day: 'numeric',
  month: 'long',
  timeZone: 'UTC',
})
const weekdayFormat = new Intl.DateTimeFormat('ru-RU', { weekday: 'short', timeZone: 'UTC' })
const weekLength = 7

export type CalendarSelection = {
  date: string | null
  week: number | null
}

type Props = {
  meetingTypeId: string
  selection: CalendarSelection
  onChange: (selection: CalendarSelection) => void
  selectedStart: string | null
  onChooseStart: (start: string) => void
  notice: string
}

export function BookingCalendar({
  meetingTypeId,
  selection,
  onChange,
  selectedStart,
  onChooseStart,
  notice,
}: Props) {
  const [result, setResult] = useState<SlotDay[] | 'error' | null>(null)
  const daysRef = useRef<HTMLDivElement>(null)
  const heading = useRef<HTMLHeadingElement>(null)

  useEffect(() => {
    if (notice || selectedStart) heading.current?.focus()
  }, [notice, selectedStart])

  useEffect(() => {
    const controller = new AbortController()
    async function load() {
      try {
        const days = await booking.getSlots(
          { meetingTypeId },
          { cache: 'no-store', signal: controller.signal },
        )
        if (!controller.signal.aborted) {
          setResult(days.length === 2 * weekLength ? days : 'error')
        }
      } catch {
        if (!controller.signal.aborted) setResult('error')
      }
    }

    void load()
    return () => controller.abort()
  }, [meetingTypeId])

  const days = Array.isArray(result) ? result : []
  const { date: selectedDate } = selection
  const selectedIndex = days.findIndex(({ date }) => date === selectedDate)
  const selectedStarts = days[selectedIndex]?.starts ?? []
  const selectedWeek = Math.max(0, Math.floor(selectedIndex / weekLength))
  const activeWeek = selection.week ?? selectedWeek
  const weeks = [days.slice(0, weekLength), days.slice(weekLength)]
  const activeDays = weeks[activeWeek]
  const nextAvailable = selectedDate
    ? days.findIndex(({ date, starts }) => date > selectedDate && starts.length > 0)
    : -1

  function focusDay(index: number) {
    requestAnimationFrame(() => {
      daysRef.current?.querySelectorAll<HTMLButtonElement>('.calendar-day')[index]?.focus()
    })
  }

  function chooseDay(day: SlotDay, index: number) {
    onChange({ date: day.date, week: Math.floor(index / weekLength) })
  }

  function changeWeek(week: number) {
    onChange({ date: selectedDate, week })
    focusDay(week * weekLength)
  }

  return (
    <div className="booking-calendar">
      <section aria-labelledby="calendar-title">
        <div className="calendar-heading">
          <h2 id="calendar-title" tabIndex={-1} ref={heading}>
            Выберите дату и время
          </h2>
          {days.length > 0 && (
            <span className="calendar-month">
              {monthFormat.formatRange(new Date(days[0].date), new Date(days.at(-1)!.date))}
            </span>
          )}
        </div>
        {notice && <p role="alert">{notice}</p>}
        {result === null && (
          <p className="muted" role="status">
            Загружаем свободное время…
          </p>
        )}
        {result === 'error' && <p role="alert">Не удалось загрузить свободное время.</p>}
        {days.length > 0 && (
          <>
            <nav className="calendar-week-nav" aria-label="Переключение недель">
              <button
                type="button"
                aria-label="Предыдущая неделя"
                disabled={activeWeek === 0}
                onClick={() => changeWeek(activeWeek - 1)}
              >
                <span aria-hidden="true">‹</span>
              </button>
              <span aria-live="polite">
                {dateFormat.formatRange(
                  new Date(activeDays[0].date),
                  new Date(activeDays.at(-1)!.date),
                )}
              </span>
              <button
                type="button"
                aria-label="Следующая неделя"
                disabled={activeWeek === weeks.length - 1}
                onClick={() => changeWeek(activeWeek + 1)}
              >
                <span aria-hidden="true">›</span>
              </button>
            </nav>
            <div className="calendar-weeks" ref={daysRef}>
              {weeks.map((days, week) => (
                <div
                  className={`calendar-week${week === activeWeek ? '' : ' calendar-week-away'}`}
                  key={days[0].date}
                >
                  {days.map((day, index) => {
                    const date = new Date(day.date)
                    const weekday = weekdayFormat.format(date)
                    const available = day.starts.length > 0
                    return (
                      <button
                        className={`calendar-day${available ? '' : ' calendar-day-empty'}`}
                        type="button"
                        key={day.date}
                        aria-label={`${dateFormat.format(date)}, ${weekday}, ${available ? 'есть свободное время' : 'свободного времени нет'}`}
                        aria-pressed={day.date === selectedDate}
                        onClick={() => chooseDay(day, week * weekLength + index)}
                      >
                        <small>{weekday}</small>
                        <strong>{date.getUTCDate()}</strong>
                      </button>
                    )
                  })}
                </div>
              ))}
            </div>
          </>
        )}
      </section>
      {selectedDate && days.length > 0 && (
        <section
          className={`calendar-times${activeWeek === selectedWeek ? '' : ' calendar-times-away'}`}
          aria-labelledby="calendar-times-title"
        >
          <div className="calendar-heading">
            <h2 id="calendar-times-title">{dateFormat.format(new Date(selectedDate))}</h2>
            <span>По Москве</span>
          </div>
          {selectedStarts.length === 0 ? (
            <div className="calendar-empty">
              <p>На эту дату нет свободного времени.</p>
              {nextAvailable >= 0 && (
                <button
                  type="button"
                  className="secondary"
                  onClick={() => {
                    chooseDay(days[nextAvailable], nextAvailable)
                    focusDay(nextAvailable)
                  }}
                >
                  Следующий доступный день
                </button>
              )}
            </div>
          ) : (
            <div className="calendar-starts">
              {selectedStarts.map((start) => (
                <button
                  type="button"
                  key={start}
                  aria-pressed={selectedStart === start}
                  onClick={() => onChooseStart(start)}
                >
                  {start.slice(11, 16)}
                </button>
              ))}
            </div>
          )}
        </section>
      )}
      {selectedDate && days.length > 0 && activeWeek !== selectedWeek && (
        <p className="calendar-week-prompt muted">
          Выберите дату на этой неделе, чтобы увидеть время.
        </p>
      )}
    </div>
  )
}
