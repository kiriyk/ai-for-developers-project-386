import {
  BookingApi,
  Configuration,
  ManageApi,
  ResponseError,
  ValidationFailureFromJSON,
} from './generated'

const config = new Configuration({ basePath: '', credentials: 'same-origin' })

export const booking = new BookingApi(config)
export const manage = new ManageApi(config)

export function hasStatus(error: unknown, status: number): error is ResponseError {
  return error instanceof ResponseError && error.response.status === status
}

export async function readFieldErrors(response: Response): Promise<Record<string, string>> {
  const { errors } = ValidationFailureFromJSON(await response.json())
  return Object.fromEntries(errors.map(({ field, code }) => [field, code]))
}
