import { useEffect, useState } from 'react'
import { booking, hasStatus } from './api/client'
import type { BookingPage } from './api/generated'
import { Wordmark } from './Brand'
import { GuestPage } from './GuestPage'
import { ManagePage } from './ManagePage'
import './app.css'

type Page =
  | { kind: 'loading' }
  | { kind: 'missing' }
  | { kind: 'error' }
  | { kind: 'ready'; data: BookingPage }

function OwnerRoute({ slug, isManage }: { slug: string; isManage: boolean }) {
  const [page, setPage] = useState<Page>({ kind: 'loading' })

  useEffect(() => {
    const controller = new AbortController()

    async function load() {
      try {
        const data = await booking.getBookingPage(
          { slug },
          { cache: 'no-store', signal: controller.signal },
        )
        if (!controller.signal.aborted) setPage({ kind: 'ready', data })
      } catch (error) {
        if (!controller.signal.aborted) {
          setPage({ kind: hasStatus(error, 404) ? 'missing' : 'error' })
        }
      }
    }

    void load()
    return () => controller.abort()
  }, [slug])

  switch (page.kind) {
    case 'loading':
      return <Message>Загружаем страницу…</Message>
    case 'missing':
      return <Message>Страница не найдена</Message>
    case 'error':
      return <Message>Не удалось загрузить страницу</Message>
    case 'ready':
      return isManage ? (
        <ManagePage slug={slug} owner={page.data.owner} />
      ) : (
        <GuestPage page={page.data} />
      )
  }
}

function Message({ children }: { children: string }) {
  return (
    <main className="page-message">
      <Wordmark />
      <p role="status">{children}</p>
    </main>
  )
}

export default function App() {
  const path = window.location.pathname
  if (path === '/') return <Message>Сервис записи на встречи.</Message>
  const route = /^\/([a-z0-9-]+)(\/manage)?\/?$/.exec(path)
  if (!route) return <Message>Страница не найдена</Message>
  const [, slug, managePath] = route
  return <OwnerRoute slug={slug} isManage={Boolean(managePath)} />
}
