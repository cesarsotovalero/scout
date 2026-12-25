import { useAbout } from './about'
import type { Named, Range, Screen } from './api'

const UNITS = { millions: 'm kr', percent: '%', years: 'years' }

/** The screen, as conditions that can be changed one by one. */
export function Conditions({ screen, onChange }: { screen: Screen; onChange: (screen: Screen) => void }) {
  const about = useAbout()
  const ranges = [
    ...about.measures.map((m) => ({ id: m.id, label: m.label, unit: UNITS[m.unit], hint: m.definition })),
    { id: 'employees', label: 'Employees', unit: '', hint: 'Number of employees today' },
  ]
  const setRange = (id: string, range: Range | null) => {
    const { [id]: _, ...others } = screen.ranges
    onChange({ ...screen, ranges: range ? { ...others, [id]: range } : others })
  }
  return (
    <section className="conditions" aria-label="Conditions">
      <label className="condition business">
        <span>Business</span>
        <input
          key={screen.about}
          defaultValue={screen.about}
          placeholder="any"
          onBlur={(event) => {
            const text = event.target.value.trim()
            if (text !== screen.about) onChange({ ...screen, about: text })
          }}
          onKeyDown={(event) => event.key === 'Enter' && event.currentTarget.blur()}
        />
      </label>
      <Choice
        label="Sector"
        options={about.sectors}
        chosen={screen.sectors}
        onChange={(sectors) => onChange({ ...screen, sectors })}
      />
      <Choice
        label="Place"
        options={about.places}
        chosen={screen.places}
        onChange={(places) => onChange({ ...screen, places })}
      />
      {ranges
        .filter((r) => r.id in screen.ranges)
        .map((r) => {
          const range = screen.ranges[r.id]!
          return (
            <fieldset className="condition" key={r.id} title={r.hint}>
              <legend>{r.label}</legend>
              <Limit label={`Least ${r.label}`} value={range.min} onChange={(min) => setRange(r.id, { ...range, min })} />
              to
              <Limit label={`Most ${r.label}`} value={range.max} onChange={(max) => setRange(r.id, { ...range, max })} />
              {r.unit}
              <button type="button" className="remove" onClick={() => setRange(r.id, null)} aria-label={`Remove ${r.label}`}>
                ×
              </button>
            </fieldset>
          )
        })}
      <select
        aria-label="Add a condition"
        value=""
        onChange={(event) => setRange(event.target.value, { min: null, max: null })}
      >
        <option value="">Add a number</option>
        {ranges
          .filter((r) => !(r.id in screen.ranges))
          .map((r) => (
            <option value={r.id} key={r.id}>
              {r.label}
            </option>
          ))}
      </select>
    </section>
  )
}

function Limit(props: { label: string; value: number | null; onChange: (value: number | null) => void }) {
  return (
    <input
      type="number"
      step="any"
      key={props.value}
      defaultValue={props.value ?? ''}
      placeholder="any"
      aria-label={props.label}
      onBlur={(event) => {
        const { value, valueAsNumber } = event.target
        const next = value === '' ? null : valueAsNumber
        if (next !== props.value) props.onChange(next)
      }}
      onKeyDown={(event) => event.key === 'Enter' && event.currentTarget.blur()}
    />
  )
}

function Choice(props: { label: string; options: Named[]; chosen: string[]; onChange: (chosen: string[]) => void }) {
  const names = props.options.filter((o) => props.chosen.includes(o.id)).map((o) => o.label)
  return (
    <details className="condition choice">
      <summary>
        <span>{props.label}</span> {names.length === 0 ? 'any' : names.length < 4 ? names.join(', ') : `${names.length} chosen`}
      </summary>
      <div>
        {props.options.map((o) => (
          <label key={o.id} className={/^[A-Z]{2}$/.test(o.id) ? 'country' : undefined}>
            <input
              type="checkbox"
              checked={props.chosen.includes(o.id)}
              onChange={(event) =>
                props.onChange(event.target.checked ? [...props.chosen, o.id] : props.chosen.filter((c) => c !== o.id))
              }
            />
            {o.label}
          </label>
        ))}
      </div>
    </details>
  )
}
