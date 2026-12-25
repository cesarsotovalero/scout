import { useEffect, useRef, useState } from 'react'
import { useAbout } from './about'
import { count } from './format'

const ROW = 15
const LABELS = 210

/**
 * The whole market: one line per sector, one dot per company, the best ranked to the right.
 * Companies that meet the conditions are marked.
 */
export function Field({ matches }: { matches: number[] }) {
  const { sector_by_rank: sectorByRank, sectors } = useAbout()
  const canvas = useRef<HTMLCanvasElement>(null)
  const [width, setWidth] = useState(0)

  useEffect(() => {
    const watch = new ResizeObserver(([entry]) => setWidth(entry!.contentRect.width))
    watch.observe(canvas.current!.parentElement!)
    return () => watch.disconnect()
  }, [])

  useEffect(() => {
    const theme = matchMedia('(prefers-color-scheme: dark)')
    const draw = () => {
      const c = canvas.current!
      const scale = devicePixelRatio
      const height = sectors.length * ROW
      c.width = width * scale
      c.height = height * scale
      const pen = c.getContext('2d')!
      pen.scale(scale, scale)
      const style = getComputedStyle(c)
      const labels = width > 640 ? LABELS : 0
      const total = sectorByRank.length
      const x = (rank: number) => labels + (1 - rank / total) * (width - labels - 6) + 3
      const y = (rank: number) => (sectorByRank[rank - 1]! + 0.5) * ROW

      const marked = new Set(matches)
      const found = new Map<number, number>()
      pen.fillStyle = style.getPropertyValue('--stone')
      for (let rank = 1; rank <= total; rank++) {
        if (marked.has(rank) && marked.size < total) {
          found.set(sectorByRank[rank - 1]!, (found.get(sectorByRank[rank - 1]!) ?? 0) + 1)
        } else {
          pen.fillRect(x(rank) - 0.5, y(rank) - 4, 1, 8)
        }
      }
      pen.fillStyle = style.getPropertyValue('--mark')
      if (marked.size < total) for (const rank of matches) pen.fillRect(x(rank) - 1, y(rank) - 6, 2, 12)

      if (labels) {
        pen.font = `13px ${style.fontFamily}`
        pen.textBaseline = 'middle'
        sectors.forEach((sector, i) => {
          pen.fillStyle = style.getPropertyValue(found.has(i) ? '--ink' : '--quiet')
          pen.fillText(sector.label, 0, (i + 0.5) * ROW + 0.5)
        })
      }
    }
    if (width) draw()
    theme.addEventListener('change', draw)
    return () => theme.removeEventListener('change', draw)
  }, [matches, sectorByRank, sectors, width])

  const all = matches.length === sectorByRank.length
  return (
    <figure className="field">
      <canvas
        ref={canvas}
        style={{ height: sectors.length * ROW }}
        role="img"
        aria-label={`${count(matches.length)} of ${count(sectorByRank.length)} companies meet the conditions.`}
      />
      <figcaption>
        <span>
          {all ? (
            <>Each line is one of {count(sectorByRank.length)} companies.</>
          ) : (
            <>
              <b className="mark-text">{count(matches.length)}</b> of {count(sectorByRank.length)} companies meet the
              conditions.
            </>
          )}
        </span>
        <span>Further right: more like the companies that private equity has bought</span>
      </figcaption>
    </figure>
  )
}
