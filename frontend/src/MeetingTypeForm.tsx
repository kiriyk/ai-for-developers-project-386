import { useEffect, useRef, useState } from 'react'
import type { FormEvent } from 'react'
import { hasStatus, manage } from './api/client'
import { ValidationFailureFromJSON } from './api/generated'
import type { MeetingType } from './api/generated'

type FormProps = {
  slug: string
  durations: number[]
  onCancel: () => void
  onCreate: (type: MeetingType) => void
  onUnauthorized: () => void
}

const titleErrors: Record<string, string> = {
  required: 'Введите название.',
  too_long: 'Введите не больше 100 символов.',
  invalid_type: 'Введите название текстом.',
}
const descriptionErrors: Record<string, string> = {
  too_long: 'Введите не больше 1000 символов.',
  invalid_type: 'Введите описание текстом.',
}

export function MeetingTypeForm({
  slug,
  durations,
  onCancel,
  onCreate,
  onUnauthorized,
}: FormProps) {
  const [fieldErrors, setFieldErrors] = useState<Record<string, string>>({})
  const [formError, setFormError] = useState('')
  const [pending, setPending] = useState(false)
  const titleRef = useRef<HTMLInputElement>(null)

  useEffect(() => {
    titleRef.current?.focus()
  }, [])

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const data = new FormData(event.currentTarget)
    setFieldErrors({})
    setFormError('')
    setPending(true)
    try {
      const type = await manage.manageCreateMeetingType({
        slug,
        newMeetingType: {
          title: String(data.get('title')),
          description: String(data.get('description')),
          durationMinutes: Number(data.get('durationMinutes')),
        },
      })
      onCreate(type)
    } catch (error) {
      if (hasStatus(error, 401)) {
        onUnauthorized()
      } else if (hasStatus(error, 422)) {
        try {
          const { errors } = ValidationFailureFromJSON(await error.response.json())
          setFieldErrors(Object.fromEntries(errors.map(({ field, code }) => [field, code])))
        } catch {
          setFormError('Не удалось прочитать ошибки полей.')
        }
      } else {
        setFormError('Не удалось сохранить тип встречи.')
      }
    } finally {
      setPending(false)
    }
  }

  const titleMessage =
    fieldErrors.title && (titleErrors[fieldErrors.title] ?? 'Проверьте название.')
  const descriptionMessage =
    fieldErrors.description && (descriptionErrors[fieldErrors.description] ?? 'Проверьте описание.')
  const durationMessage = fieldErrors.durationMinutes && 'Выберите доступную длительность.'
  const message = formError || (fieldErrors.body && 'Проверьте введённые данные.')

  return (
    <form className="manage-form" noValidate onSubmit={submit}>
      <h2>Новый тип встречи</h2>
      <label>
        Название
        <input
          ref={titleRef}
          name="title"
          required
          aria-invalid={Boolean(titleMessage)}
          aria-describedby={titleMessage ? 'title-error' : undefined}
        />
        {titleMessage && <FieldError id="title-error">{titleMessage}</FieldError>}
      </label>
      <label>
        Описание
        <textarea
          name="description"
          rows={3}
          aria-invalid={Boolean(descriptionMessage)}
          aria-describedby={descriptionMessage ? 'description-error' : undefined}
        />
        {descriptionMessage && <FieldError id="description-error">{descriptionMessage}</FieldError>}
      </label>
      <label>
        Длительность
        <select
          name="durationMinutes"
          defaultValue={durations.includes(30) ? 30 : durations[0]}
          aria-invalid={Boolean(durationMessage)}
          aria-describedby={durationMessage ? 'duration-error' : undefined}
        >
          {durations.map((minutes) => (
            <option key={minutes} value={minutes}>
              {minutes} мин
            </option>
          ))}
        </select>
        {durationMessage && <FieldError id="duration-error">{durationMessage}</FieldError>}
      </label>
      {message && <FieldError id="type-form-error">{message}</FieldError>}
      <div className="form-actions">
        <button className="primary" disabled={pending}>
          Сохранить
        </button>
        <button className="secondary" type="button" disabled={pending} onClick={onCancel}>
          Отмена
        </button>
      </div>
    </form>
  )
}

function FieldError({ children, id }: { children: string; id: string }) {
  return (
    <span className="field-error" id={id} role="alert">
      {children}
    </span>
  )
}
