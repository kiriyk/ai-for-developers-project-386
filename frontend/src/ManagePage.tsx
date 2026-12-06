import { useCallback, useEffect, useState } from 'react'
import type { FormEvent } from 'react'
import { hasStatus, manage } from './api/client'
import type { MeetingTypeList, OwnerProfile } from './api/generated'
import { Profile, Wordmark } from './Brand'
import { MeetingTypeForm } from './MeetingTypeForm'
import { AvailableDurationsForm } from './AvailableDurationsForm'
import { UpcomingBookings } from './UpcomingBookings'

type Cabinet =
  | { kind: 'loading' }
  | { kind: 'login' }
  | { kind: 'error' }
  | { kind: 'ready'; data: MeetingTypeList }

export function ManagePage({ slug, owner }: { slug: string; owner: OwnerProfile }) {
  const [cabinet, setCabinet] = useState<Cabinet>({ kind: 'loading' })
  const [section, setSection] = useState<'bookings' | 'types'>('bookings')
  const [editor, setEditor] = useState<'type' | 'durations' | null>(null)
  const [opening, setOpening] = useState(false)
  const [openError, setOpenError] = useState(false)

  useEffect(() => {
    const controller = new AbortController()

    async function load() {
      try {
        const data = await manage.manageListMeetingTypes({ slug }, { signal: controller.signal })
        if (!controller.signal.aborted) setCabinet({ kind: 'ready', data })
      } catch (error) {
        if (!controller.signal.aborted) {
          setCabinet({ kind: hasStatus(error, 401) ? 'login' : 'error' })
        }
      }
    }

    void load()
    return () => controller.abort()
  }, [slug])

  const showLogin = useCallback(() => {
    setEditor(null)
    setCabinet({ kind: 'login' })
  }, [])

  function showSection(next: 'bookings' | 'types') {
    setEditor(null)
    setOpenError(false)
    setSection(next)
  }

  async function openEditor(next: 'type' | 'durations') {
    setOpening(true)
    setOpenError(false)
    try {
      const data = await manage.manageListMeetingTypes({ slug })
      setCabinet({ kind: 'ready', data })
      setEditor(next)
    } catch (error) {
      if (hasStatus(error, 401)) showLogin()
      else setOpenError(true)
    } finally {
      setOpening(false)
    }
  }

  return (
    <main className="manage">
      <header className="manage-header">
        <Wordmark />
        <a href={`/${slug}`}>Страница записи</a>
      </header>
      <div className="manage-layout">
        <section className="manage-intro">
          <Profile owner={owner} />
          <h1>Кабинет владельца</h1>
          {cabinet.kind === 'ready' && editor === null && (
            <div className="manage-sections" role="group" aria-label="Раздел кабинета">
              <button
                type="button"
                className="secondary"
                aria-pressed={section === 'bookings'}
                disabled={opening}
                onClick={() => showSection('bookings')}
              >
                Предстоящие встречи
              </button>
              <button
                type="button"
                className="secondary"
                aria-pressed={section === 'types'}
                disabled={opening}
                onClick={() => showSection('types')}
              >
                Типы встреч
              </button>
            </div>
          )}
          {cabinet.kind === 'ready' && editor === null && (
            <div className="form-actions manage-actions">
              <button
                type="button"
                className="primary"
                disabled={opening}
                onClick={() => void openEditor('type')}
              >
                Создать тип встречи
              </button>
              <button
                type="button"
                className="secondary"
                disabled={opening}
                onClick={() => void openEditor('durations')}
              >
                Настроить длительности
              </button>
            </div>
          )}
        </section>
        <section className="manage-work">
          {openError && (
            <p className="field-error" role="alert">
              Не удалось загрузить доступные длительности.
            </p>
          )}
          {cabinet.kind === 'loading' && <p role="status">Загружаем кабинет…</p>}
          {cabinet.kind === 'error' && <p role="alert">Не удалось загрузить кабинет.</p>}
          {cabinet.kind === 'login' && (
            <LoginForm slug={slug} onLogin={(data) => setCabinet({ kind: 'ready', data })} />
          )}
          {cabinet.kind === 'ready' &&
            (editor === 'type' ? (
              <MeetingTypeForm
                slug={slug}
                durations={cabinet.data.availableDurations}
                onCancel={() => setEditor(null)}
                onUnauthorized={showLogin}
                onCreate={(type) => {
                  setCabinet({
                    kind: 'ready',
                    data: {
                      ...cabinet.data,
                      meetingTypes: [...cabinet.data.meetingTypes, type],
                    },
                  })
                  showSection('types')
                }}
              />
            ) : editor === 'durations' ? (
              <AvailableDurationsForm
                slug={slug}
                durations={cabinet.data.availableDurations}
                onCancel={() => setEditor(null)}
                onUnauthorized={showLogin}
                onSave={(availableDurations) => {
                  setCabinet({ kind: 'ready', data: { ...cabinet.data, availableDurations } })
                  setEditor(null)
                }}
              />
            ) : section === 'bookings' ? (
              <UpcomingBookings slug={slug} onUnauthorized={showLogin} />
            ) : (
              <>
                <h2>Типы встреч</h2>
                {cabinet.data.meetingTypes.length === 0 ? (
                  <p className="muted">У вас пока нет типов встреч.</p>
                ) : (
                  <ul className="type-list">
                    {cabinet.data.meetingTypes.map((type) => (
                      <li key={type.id}>
                        <div className="type-summary">
                          <h3>{type.title}</h3>
                          <span className="duration">{type.durationMinutes} мин</span>
                        </div>
                        {type.description && <p className="type-description">{type.description}</p>}
                      </li>
                    ))}
                  </ul>
                )}
              </>
            ))}
        </section>
      </div>
    </main>
  )
}

function LoginForm({ slug, onLogin }: { slug: string; onLogin: (data: MeetingTypeList) => void }) {
  const [pending, setPending] = useState(false)
  const [error, setError] = useState('')

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const input = new FormData(event.currentTarget).get('password')
    if (typeof input !== 'string') return

    setPending(true)
    setError('')
    try {
      await manage.manageSignIn({ slug, ownerLogin: { password: input } })
      onLogin(await manage.manageListMeetingTypes({ slug }))
    } catch (error) {
      setError(hasStatus(error, 401) ? 'Не удалось войти. Проверьте пароль.' : 'Не удалось войти.')
    } finally {
      setPending(false)
    }
  }

  return (
    <form className="meeting-form" onSubmit={submit}>
      <h2>Вход в кабинет</h2>
      <label>
        Пароль
        <input
          name="password"
          type="password"
          autoComplete="current-password"
          required
          aria-describedby={error ? 'login-error' : undefined}
        />
      </label>
      {error && (
        <p id="login-error" className="field-error" role="alert">
          {error}
        </p>
      )}
      <button className="primary" disabled={pending}>
        Войти
      </button>
    </form>
  )
}
