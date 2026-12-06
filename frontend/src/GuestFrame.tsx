import { useEffect, useRef } from 'react'
import type { ReactNode } from 'react'

const crestEdge = [
  [19, 47],
  [62, 42],
  [87, 36.5],
  [113, 28.5],
  [132, 25],
  [152, 27],
  [176, 29],
  [190, 21],
] as const
const apronEdge = [
  [14, 23],
  [103, 23],
  [128, 24.5],
  [157, 26],
  [178, 26],
  [190, 29],
] as const
const mobileCrestGuide = [
  [20, 55],
  [62, 54],
  [87, 49],
  [113, 42],
  [132, 39],
  [151, 42],
  [176, 47],
  [190, 41],
] as const
const curlWidth = 22

export function GuestFrame({ children }: { children: ReactNode }) {
  const crest = useRef<HTMLCanvasElement>(null)
  const apron = useRef<HTMLCanvasElement>(null)

  useEffect(() => {
    const top = crest.current
    const bottom = apron.current
    if (!top || !bottom) return

    const resize = new ResizeObserver(() => {
      paintTrim(top, true)
      paintTrim(bottom, false)
    })
    resize.observe(top)
    resize.observe(bottom)
    return () => resize.disconnect()
  }, [])

  return (
    <article className="guest-frame" aria-label="Запись на встречу">
      <div className="frame-art" aria-hidden="true">
        <span className="jamb jamb-start" />
        <span className="jamb jamb-end" />
        <canvas className="crest" ref={crest} />
        <canvas className="apron" ref={apron} />
      </div>
      {children}
    </article>
  )
}

function trace(guide: readonly (readonly [number, number])[], position: number) {
  const index = guide.findIndex(([x]) => x >= position)
  if (index < 0) return guide[guide.length - 1][1]
  if (index === 0) return guide[0][1]
  const [x0, y0] = guide[index - 1]
  const [x1, y1] = guide[index]
  return y0 + ((y1 - y0) * (position - x0)) / (x1 - x0)
}

function paintCurlPair(
  ctx: CanvasRenderingContext2D,
  width: number,
  x: number,
  y: number,
  horizontalScale: number,
  verticalScale: number,
) {
  for (const [start, direction] of [
    [x, 1],
    [width - x, -1],
  ]) {
    const px = (offset: number) => start + direction * offset * horizontalScale
    const py = (offset: number) => y + offset * verticalScale
    ctx.beginPath()
    ctx.moveTo(start, y)
    ctx.bezierCurveTo(px(7), y, px(8), py(-4.7), px(16), py(-4.7))
    ctx.bezierCurveTo(px(21), py(-4.7), px(22), py(-1.2), px(19.2), py(0.7))
    ctx.bezierCurveTo(px(16.2), py(2.5), px(14.1), py(0.2), px(16.1), py(-0.8))
    ctx.stroke()
  }
}

function paintRosette(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  crown: boolean,
  scale: number,
) {
  const petals = crown ? 6 : 5
  const radius = (crown ? 3.8 : 3.15) * scale
  ctx.fillStyle = '#f4f9ff'
  for (let index = 0; index < petals; index += 1) {
    const angle = -Math.PI / 2 + (index * 2 * Math.PI) / petals
    ctx.beginPath()
    ctx.arc(x + Math.cos(angle) * radius, y + Math.sin(angle) * radius, 1.5 * scale, 0, 2 * Math.PI)
    ctx.fill()
  }
  ctx.fillStyle = '#b5cbe0'
  ctx.beginPath()
  ctx.arc(x, y, 1.9 * scale, 0, 2 * Math.PI)
  ctx.fill()
}

function paintDesktopCurls(
  ctx: CanvasRenderingContext2D,
  width: number,
  height: number,
  crown: boolean,
) {
  const end = width / 2 - 28
  const curls: { x: number; size: number }[] = []

  function band(x: number) {
    const position = (380 * x) / width
    return crown
      ? [(height * trace(crestEdge, position)) / 70, (height * 59) / 70]
      : [(height * 11) / 32, (height * trace(apronEdge, position)) / 32]
  }

  for (let x = width * 0.058; x < end;) {
    const [upper, lower] = band(x + 16)
    const depth = lower - upper
    const size = crown ? Math.min(46, 22 + 0.74 * depth) : Math.min(40, 20 + 0.88 * depth)
    if (x + size > end) break
    curls.push({ x, size })
    x += size + 8
  }

  const last = curls.at(-1)
  const spare = last ? Math.max(0, end - last.x - last.size) : 0
  curls.forEach(({ x, size }, index) => {
    const start = x + (index * spare) / Math.max(1, curls.length - 1)
    const [upper, lower] = band(start + size / 2)
    const verticalScale = Math.min(crown ? 2.15 : 1.45, 0.55 + (lower - upper) / 17)
    const y = (upper + lower) / 2 + 1.95 * verticalScale
    paintCurlPair(ctx, width, start, y, size / curlWidth, verticalScale)
  })
}

function paintMobileCurls(
  ctx: CanvasRenderingContext2D,
  width: number,
  height: number,
  crown: boolean,
) {
  const first = width * 0.058
  const last = width / 2 - 26 - curlWidth
  const stride = width < 350 ? 22 : 29
  const pairs = Math.max(1, Math.floor((last - first) / stride) + 1)

  for (let index = 0; index < pairs; index += 1) {
    const x = first + ((last - first) * index) / Math.max(1, pairs - 1)
    const y = crown
      ? (trace(mobileCrestGuide, ((x + curlWidth / 2) * 380) / width) * height) / 70
      : (19 * height) / 32
    paintCurlPair(ctx, width, x, y, 1, 1)
  }
}

function paintTrim(canvas: HTMLCanvasElement, crown: boolean) {
  const { width, height } = canvas.getBoundingClientRect()
  if (!width || !height) return
  const density = Math.min(window.devicePixelRatio || 1, 3)
  canvas.width = Math.round(width * density)
  canvas.height = Math.round(height * density)

  const ctx = canvas.getContext('2d')
  if (!ctx) return
  ctx.scale(density, density)
  ctx.strokeStyle = '#f4f9ff'
  ctx.lineWidth = 1.55
  ctx.lineCap = 'round'
  ctx.lineJoin = 'round'

  const mobile = window.matchMedia('(max-width: 560px)').matches
  if (mobile) paintMobileCurls(ctx, width, height, crown)
  else paintDesktopCurls(ctx, width, height, crown)
  const rosetteScale = mobile ? 1 : crown ? 1.37 : 1.2
  paintRosette(ctx, width / 2, height * (crown ? 41 / 70 : 20 / 32), crown, rosetteScale)
}
