import type { OwnerProfile } from './api/generated'

export function Wordmark() {
  return (
    <span className="wordmark">
      <span>О</span>кошко
    </span>
  )
}

export function Profile({ owner }: { owner: OwnerProfile }) {
  return (
    <p className="profile">
      <span className="avatar" aria-hidden="true">
        {owner.initials}
      </span>
      <span>{owner.displayName}</span>
    </p>
  )
}
