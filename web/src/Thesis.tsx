import { useState } from 'react'
import { useSearchParams } from 'react-router'
import { type Longlist, type Reading, type Screen, ask, useAnswer } from './api'
import { useAbout } from './about'
import { Conditions } from './Conditions'
import { Field } from './Field'
import { Rows } from './Rows'

const EMPTY: Screen = { about: '', sectors: [], counties: [], ranges: {} }

const EXAMPLES = [
  'Plumbing, heating and ventilation installers in Western Norway with sales of 50 to 500 million kroner, profitable and family-owned.',
  'Software companies for the public sector or for health care, growing more than 15% a year.',
  'Suppliers of equipment to fish farms, with an operating margin above 10% and at least 100 million kroner in revenue.',
]

/** The screen is kept in the address, so that a longlist can be shared and the back button works. */
function fromAddress(text: string | null): Screen {
  try {
    return { ...EMPTY, ...JSON.parse(text ?? '{}') }
  } catch {
    return EMPTY
  }
}

export function ThesisView() {
  const [params, setParams] = useSearchParams()
  const screen = fromAddress(params.get('screen'))
  const [thesis, setThesis] = useState(params.get('thesis') ?? '')
  const [reading, setReading] = useState<Partial<Reading>>({})
  const [state, setState] = useState<'ready' | 'reading' | { error: string }>('ready')
  const list = useAnswer<Longlist>('/longlist', screen)

  const show = (next: Screen, text = thesis) =>
    setParams({ ...(text && { thesis: text }), screen: JSON.stringify(next) })

  async function read(text: string) {
    setThesis(text)
    setState('reading')
    try {
      const answer = await ask<Reading>('/thesis', { text })
      setReading(answer)
      show(answer.screen, text)
      setState('ready')
    } catch (error) {
      setState({ error: (error as Error).message })
    }
  }

  if (useAbout().sector_by_rank.length === 0)
    return (
      <>
        <h1>There are no companies yet</h1>
        <p>
          Run <code>scout sync</code> to download them, then <code>scout embed</code>, and start Scout again.
        </p>
      </>
    )
  const filtered = JSON.stringify(screen) !== JSON.stringify(EMPTY)
  return (
    <>
      <title>Scout</title>
      <form
        className="thesis"
        onSubmit={(event) => {
          event.preventDefault()
          if (thesis.trim()) void read(thesis)
        }}
      >
        <h1>
          <label htmlFor="thesis">What would you buy?</label>
        </h1>
        <textarea
          id="thesis"
          rows={3}
          value={thesis}
          onChange={(event) => setThesis(event.target.value)}
          placeholder="Write your investment thesis: the business, the place, the size, the growth."
        />
        <div className="actions">
          <button className="main" disabled={state === 'reading' || !thesis.trim()}>
            {state === 'reading' ? 'Reading the thesis' : 'Find companies'}
          </button>
          {filtered && (
            <button
              type="button"
              onClick={() => {
                setThesis('')
                setReading({})
                setParams({})
              }}
            >
              Start over
            </button>
          )}
        </div>
      </form>
      {typeof state === 'object' && (
        <p className="problem">
          The thesis could not be read. Start a model server or set the conditions below yourself. {state.error}
        </p>
      )}
      {!filtered && (
        <ul className="examples">
          {EXAMPLES.map((example) => (
            <li key={example}>
              <button type="button" disabled={state === 'reading'} onClick={() => void read(example)}>
                {example}
              </button>
            </li>
          ))}
        </ul>
      )}

      <Conditions screen={screen} onChange={(next) => show(next)} />
      {reading.not_covered && reading.not_covered.length > 0 && (
        <p className="note">
          <b>Check by hand:</b> {reading.not_covered.join(', ')}. The public accounts don't say.
        </p>
      )}
      {reading.dropped && reading.dropped.length > 0 && (
        <p className="note">
          <b>Left out:</b> {reading.dropped.join(', ')}. The model suggested it, but your thesis doesn't state it.
        </p>
      )}

      {list.error && <p className="problem">There is no longlist. {list.error}</p>}
      {list.data && (
        <>
          <Field matches={list.data.matches} />
          <h2>{heading(list.data)}</h2>
          {list.data.rows.length > 0 && (
            <Rows rows={list.data.rows} {...(screen.about && { fit: 'Fit to thesis' })} />
          )}
        </>
      )}
    </>
  )
}

function heading({ matches, rows }: Longlist): string {
  if (matches.length === 0) return 'No company meets all conditions. Remove one, or widen a range.'
  return rows.length < matches.length ? `The ${rows.length} best ranked` : 'Best ranked first'
}
