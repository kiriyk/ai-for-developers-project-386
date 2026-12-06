import { useEffect, useRef, useState } from 'react'
import type { FormEvent } from 'react'
import { hasStatus, manage, readFieldErrors } from './api/client'

type Props = {
  slug: string
  durations: number[]
  onCancel: () => void
  onSave: (durations: number[]) => void
  onUnauthorized: () => void
}

const durationErrors: Record<string, string> = {
  invalid_type: 'Введите целое число минут.',
  out_of_range: 'Введите от 15 до 720 минут.',
  invalid_step: 'Введите число, кратное 15.',
  duplicate: 'Такая длительность уже указана.',
}

export function AvailableDurationsForm({
  slug,
  durations,
  onCancel,
  onSave,
  onUnauthorized,
}: Props) {
  const [rows, setRows] = useState(() =>
    durations.map((value, id) => ({ id, value: String(value) })),
  )
  const nextId = useRef(durations.length)
  const firstDuration = useRef<HTMLInputElement>(null)
  const [errors, setErrors] = useState<Record<string, string>>({})
  const [formError, setFormError] = useState('')
  const [pending, setPending] = useState(false)

  useEffect(() => {
    firstDuration.current?.focus()
  }, [])

  function addDuration() {
    const id = nextId.current++
    setRows([...rows, { id, value: '' }])
    setErrors({})
  }

  function removeDuration(id: number) {
    setRows(rows.filter((row) => row.id !== id))
    setErrors({})
  }

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const values = rows.map(({ value }) => (value === '' ? NaN : Number(value)))
    setErrors({})
    setFormError('')
    setPending(true)
    try {
      await manage.manageUpdateAvailableDurations({
        slug,
        availableDurations: { availableDurations: values },
      })
      onSave(values)
    } catch (error) {
      if (hasStatus(error, 401)) {
        onUnauthorized()
      } else if (hasStatus(error, 422)) {
        try {
          setErrors(await readFieldErrors(error.response))
        } catch {
          setFormError('Не удалось прочитать ошибки полей.')
        }
      } else {
        setFormError('Не удалось сохранить длительности.')
      }
    } finally {
      setPending(false)
    }
  }

  const listError =
    errors.availableDurations === 'required'
      ? 'Добавьте хотя бы одну длительность.'
      : (errors.availableDurations || errors.body) && 'Проверьте список длительностей.'

  return (
    <form className="meeting-form" noValidate onSubmit={submit}>
      <h2>Доступные длительности</h2>
      <p className="muted" id="duration-settings-hint">
        От 15 до 720 минут с шагом 15. Список применяется к новым типам встреч.
      </p>
      {rows.map(({ id, value }, index) => {
        const code = errors[`availableDurations.${index}`]
        const message = code && (durationErrors[code] ?? 'Проверьте длительность.')
        const errorId = `duration-setting-${id}-error`
        return (
          <div className="duration-setting" key={id}>
            <label>
              Длительность {index + 1}, мин
              <input
                ref={index === 0 ? firstDuration : undefined}
                type="number"
                min={15}
                max={720}
                step={15}
                inputMode="numeric"
                required
                disabled={pending}
                value={value}
                onChange={(event) =>
                  setRows(
                    rows.map((row) => (row.id === id ? { id, value: event.target.value } : row)),
                  )
                }
                aria-invalid={Boolean(message)}
                aria-describedby={message ? errorId : undefined}
              />
            </label>
            <button
              type="button"
              className="secondary"
              disabled={pending}
              aria-label={`Убрать длительность ${index + 1}`}
              onClick={() => removeDuration(id)}
            >
              Убрать
            </button>
            {message && (
              <p className="field-error" id={errorId} role="alert">
                {message}
              </p>
            )}
          </div>
        )
      })}
      <button
        type="button"
        className="secondary"
        disabled={pending}
        aria-describedby={listError ? 'duration-list-error' : 'duration-settings-hint'}
        onClick={addDuration}
      >
        Добавить длительность
      </button>
      {listError && (
        <p className="field-error" id="duration-list-error" role="alert">
          {listError}
        </p>
      )}
      {formError && (
        <p className="field-error" role="alert">
          {formError}
        </p>
      )}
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
