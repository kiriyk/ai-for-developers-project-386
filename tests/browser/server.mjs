import { spawn } from 'node:child_process'
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

const directory = mkdtempSync(join(tmpdir(), 'okoshko-browser-'))
const server = spawn('cargo', ['run', '--locked', '--package', 'okoshko_backend'], {
  env: {
    ...process.env,
    OKOSHKO_DATABASE_PATH: join(directory, 'okoshko.sqlite3'),
    OKOSHKO_FRONTEND_DIR: 'frontend/dist',
    OKOSHKO_LISTEN_ADDR: '127.0.0.1:0',
  },
  stdio: 'inherit',
})

process.once('SIGTERM', () => server.kill('SIGTERM'))
server.once('error', (error) => console.error(error))
server.once('close', (code) => {
  rmSync(directory, { recursive: true, force: true })
  process.exitCode = code ?? 1
})
