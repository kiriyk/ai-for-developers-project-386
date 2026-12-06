import { useEffect, useRef, useState } from 'react'
import type { FormEvent } from 'react'
import { booking, hasStatus, readFieldErrors } from './api/client'
import type { MeetingType } from './api/generated'
import { meetingDate, meetingTime } from './meetingTime'

export type GuestContact = { name: string; email: string }

type BookingDetails = { meeting: MeetingType; startsAt: string }

type Props = BookingDetails & {
  contact: GuestContact
  pending: boolean
  onPendingChange: (pending: boolean) => void
  onChange: (contact: GuestContact) => void
  onBack: () => void
  onBooked: () => void
  onUnavailable: (reason: 'taken' | 'stale') => void
}

const nameErrors: Record<string, string> = {
  required: 'Введите имя.',
  too_long: 'Введите не больше 100 символов.',
}

const emailErrors: Record<string, string> = {
  required: 'Введите email.',
  too_long: 'Введите не больше 254 символов.',
  invalid_format: 'Проверьте формат email.',
}

function BookingSummary({ meeting, startsAt }: BookingDetails) {
  const start = new Date(startsAt)
  return (
    <p className="muted">
      {meeting.title},{' '}
      <time dateTime={startsAt}>
        {meetingDate.format(start)} в {meetingTime.format(start)}
      </time>{' '}
      по Москве, {meeting.durationMinutes} мин.
    </p>
  )
}

export function BookingForm({
  meeting,
  startsAt,
  contact,
  pending,
  onPendingChange,
  onChange,
  onBack,
  onBooked,
  onUnavailable,
}: Props) {
  const [fieldErrors, setFieldErrors] = useState<Record<string, string>>({})
  const [formError, setFormError] = useState('')
  const heading = useRef<HTMLHeadingElement>(null)

  useEffect(() => {
    heading.current?.focus()
  }, [])

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    if (pending) return
    onPendingChange(true)
    setFieldErrors({})
    setFormError('')
    try {
      await booking.createBooking({
        newBooking: { meetingTypeId: meeting.id, startsAt, ...contact },
      })
      onBooked()
    } catch (error) {
      const isConflict = hasStatus(error, 409)
      if (!isConflict && !hasStatus(error, 422)) {
        setFormError('Не удалось сохранить запись.')
        return
      }

      try {
        const errors = await readFieldErrors(error.response)
        if (isConflict) {
          if (errors.startsAt === 'slot_taken') onUnavailable('taken')
          else setFormError('Не удалось сохранить запись.')
        } else if (errors.startsAt === 'out_of_range') {
          onUnavailable('stale')
        } else {
          setFieldErrors(errors)
        }
      } catch {
        setFormError('Не удалось прочитать ошибки полей.')
      }
    } finally {
      onPendingChange(false)
    }
  }

  const nameMessage = fieldErrors.name && (nameErrors[fieldErrors.name] ?? 'Проверьте имя.')
  const emailMessage = fieldErrors.email && (emailErrors[fieldErrors.email] ?? 'Проверьте email.')
  const message =
    formError ||
    ((fieldErrors.startsAt || fieldErrors.meetingTypeId || fieldErrors.body) &&
      'Не удалось записаться на выбранное время.')

  return (
    <form className="booking-form meeting-form" aria-busy={pending} noValidate onSubmit={submit}>
      <button className="secondary" type="button" disabled={pending} onClick={onBack}>
        Изменить время
      </button>
      <h2 tabIndex={-1} ref={heading}>
        Подтвердите запись
      </h2>
      <BookingSummary meeting={meeting} startsAt={startsAt} />
      <div className="booking-field">
        <label>
          Имя
          <input
            name="name"
            autoComplete="name"
            required
            disabled={pending}
            value={contact.name}
            onChange={(event) => onChange({ ...contact, name: event.target.value })}
            aria-invalid={Boolean(nameMessage)}
            aria-describedby={nameMessage ? 'guest-name-error' : undefined}
          />
        </label>
        {nameMessage && (
          <span id="guest-name-error" className="field-error" role="alert">
            {nameMessage}
          </span>
        )}
      </div>
      <div className="booking-field">
        <label>
          Email
          <input
            name="email"
            type="email"
            autoComplete="email"
            required
            disabled={pending}
            value={contact.email}
            onChange={(event) => onChange({ ...contact, email: event.target.value })}
            aria-invalid={Boolean(emailMessage)}
            aria-describedby={emailMessage ? 'guest-email-error' : undefined}
          />
        </label>
        {emailMessage && (
          <span id="guest-email-error" className="field-error" role="alert">
            {emailMessage}
          </span>
        )}
      </div>
      {message && (
        <p className="field-error" role="alert">
          {message}
        </p>
      )}
      <button className="primary" disabled={pending}>
        Подтвердить запись
      </button>
    </form>
  )
}

export function BookingConfirmation({ meeting, startsAt }: BookingDetails) {
  const heading = useRef<HTMLHeadingElement>(null)

  useEffect(() => {
    heading.current?.focus()
  }, [])

  return (
    <section className="booking-confirmation" aria-labelledby="booking-confirmation-title">
      <h2 id="booking-confirmation-title" tabIndex={-1} ref={heading}>
        Вы записаны
      </h2>
      <BookingSummary meeting={meeting} startsAt={startsAt} />
    </section>
  )
}
