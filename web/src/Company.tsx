import { useState } from 'react'
import { Link, useParams } from 'react-router'
import { useAbout } from './about'
import { type CompanyPage, type Deal, type Row, type Year, useAnswer } from './api'
import { companyName, count, day, millions, rangeText, reasonText, webAddress } from './format'
import { Rows } from './Rows'

const LINES: [keyof Year & ('revenue' | 'operating_profit' | 'net_profit' | 'total_assets' | 'equity' | 'cash'), string][] = [
  ['revenue', 'Revenue'],
  ['operating_profit', 'Operating profit'],
  ['net_profit', 'Net profit'],
  ['total_assets', 'Total assets'],
  ['equity', 'Equity'],
  ['cash', 'Cash'],
]

export function CompanyView() {
  const { id } = useParams()
  const { data, error } = useAnswer<CompanyPage>(`/companies/${id}`)
  if (error) return <p className="problem">There is no company with this number. <Link to="/">Back to the longlist</Link></p>
  if (!data || data.id !== id) return null
  const website = webAddress(data.website)
  const name = companyName(data.name)
  const isSwedish = data.id.startsWith('SE-')
  return (
    <>
      <title>{`${name}, Scout`}</title>
      <h1>{name}</h1>
      <p className="quiet">
        {data.industry_name}
        {data.municipality && `, ${companyName(data.municipality)}`}. Organisation number {data.id.slice(3)}
        {data.employees !== null && `, ${count(data.employees)} employees`}
        {data.founded && `, founded in ${data.founded.slice(0, 4)}`}.{' '}
        {website && <a href={website} rel="noreferrer">Website</a>}
      </p>
      <blockquote
        lang={isSwedish ? 'sv' : 'no'}
        cite={isSwedish ? undefined : `https://virksomhet.brreg.no/nb/oppslag/enheter/${data.id.slice(3)}`}
      >
        {data.activity}
      </blockquote>
      {data.ranking?.deal && <Sold deal={data.ranking.deal} />}
      <div className="two">
        <Accounts years={data.years} />
        {data.ranking ? <Why row={data.ranking} /> : <p>This company can't be ranked. It has no recent accounts in kroner.</p>}
      </div>
      {isSwedish && data.ranking && (
        <p className="note">The ranking has learned from Norwegian deals only. Nobody has tested how well it works for Swedish companies.</p>
      )}
      {data.ranking && <Similar key={data.id} id={data.id} />}
    </>
  )
}

function Sold({ deal }: { deal: Deal }) {
  return (
    <p className="sold">
      Sold to {deal.buyer}
      {deal.investor && deal.investor !== deal.buyer && ` (${deal.investor})`}, notified on{' '}
      <a href={deal.source}>{day(deal.notified)}</a>. It is probably not for sale now.
    </p>
  )
}

function Accounts({ years }: { years: Year[] }) {
  const currency = years[0]?.currency
  return (
    <section>
      <h2>Accounts</h2>
      <table className="accounts">
        <caption>
          Millions of {currency}. {years[0]?.group ? 'Accounts of the group.' : 'Accounts of the company itself.'}
        </caption>
        <thead>
          <tr>
            <td />
            {years.map((y) => (
              <th scope="col" className="number" key={y.end}>
                {y.report_url ? <a href={y.report_url}>{y.end.slice(0, 4)}</a> : y.end.slice(0, 4)}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {LINES.map(([key, label]) => (
            <tr key={key}>
              <th scope="row">{label}</th>
              {years.map((y) => (
                <td className="number" key={y.end}>
                  {millions(y[key])}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
      {years.some((y) => y.failed_checks > 0) && (
        <p className="note">
          The numbers of {years.filter((y) => y.failed_checks > 0).map((y) => y.end.slice(0, 4)).join(' and ')} don't add up in
          the register. Read the filed report before you use them.
        </p>
      )}
    </section>
  )
}

function Why({ row }: { row: Row }) {
  const { measures, sectors, sector_by_rank, as_of } = useAbout()
  const sector = sectors.find((s) => s.id === row.sector)?.label ?? ''
  const reasons = row.reasons.filter((r) => r.points !== 0)
  const longest = Math.max(...reasons.map((r) => Math.abs(r.points)), 0.01)
  return (
    <section>
      <h2>
        Ranked {count(row.rank)} of {count(sector_by_rank.length)}
      </h2>
      <table className="terms">
        <caption>
          Each bar is one part of the score. To the right speaks for the company, to the left against it. As of {day(as_of)}.
        </caption>
        <tbody>
          {reasons.map((r) => (
            <tr key={r.input}>
              <th scope="row">
                {reasonText(r, measures, sector)}
                {(r.from !== null || r.to !== null) && (
                  <small>compared as {rangeText({ min: r.from, max: r.to })}</small>
                )}
              </th>
              <td>
                <span className="hidden">{r.points.toFixed(2)}</span>
                <span
                  className={r.points < 0 ? 'points down' : 'points up'}
                  style={{ '--size': `${(Math.abs(r.points) / longest) * 50}%` } as React.CSSProperties}
                />
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  )
}

function Similar({ id }: { id: string }) {
  const [addOns, setAddOns] = useState(false)
  const { data, error } = useAnswer<Row[]>(`/companies/${id}/similar?add_ons=${addOns}`)
  return (
    <section>
      <h2>Companies that do the same</h2>
      <label className="switch">
        <input type="checkbox" checked={addOns} onChange={(event) => setAddOns(event.target.checked)} />
        Only possible add-ons, with at most a third of its revenue
      </label>
      {error && <p className="problem">{error}</p>}
      {data?.length === 0 && <p>None found. Run <code>scout embed</code> if you haven't yet.</p>}
      {data && data.length > 0 && <Rows rows={data} fit="Similarity" />}
    </section>
  )
}
