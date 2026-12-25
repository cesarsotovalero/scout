import { Link } from 'react-router'
import type { Row } from './api'
import { useAbout } from './about'
import { companyName, count, measured, reasonText } from './format'

/** Terms of the score below this hardly change a rank. */
const NOTABLE = 0.15

export function Rows({ rows, fit }: { rows: Row[]; fit?: string }) {
  const { measures, sectors } = useAbout()
  const at = (id: string) => measures.findIndex((m) => m.id === id)
  const columns = ['revenue', 'margin', 'growth'].map((id) => ({ ...measures[at(id)]!, index: at(id) }))
  return (
    <div className="scroll">
      <table className="rows">
        <thead>
          <tr>
            <th scope="col" className="number">
              Rank
            </th>
            <th scope="col">Company</th>
            {columns.map((c) => (
              <th scope="col" className="number" key={c.id} title={c.definition}>
                {c.label}
              </th>
            ))}
            <th scope="col">What moves its rank</th>
            {fit && (
              <th scope="col" className="number">
                {fit}
              </th>
            )}
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => {
            const sector = sectors.find((s) => s.id === row.sector)?.label ?? ''
            const text = (points: 1 | -1, most: number) =>
              row.reasons
                .filter((r) => r.points * points > NOTABLE)
                .slice(0, most)
                .map((r) => reasonText(r, measures, sector))
                .join(', ')
            const [up, down] = [text(1, 3), text(-1, 1)]
            return (
              <tr key={row.id}>
                <td className="number">{count(row.rank)}</td>
                <th scope="row">
                  <Link to={`/companies/${row.id}`}>{companyName(row.name)}</Link>
                  <small>
                    {row.industry_name}
                    {row.municipality && `, ${companyName(row.municipality)}`}
                  </small>
                  {row.deal && <small className="sold">Sold in {row.deal.notified.slice(0, 4)} to {row.deal.buyer}</small>}
                </th>
                {columns.map((c) => (
                  <td className="number" key={c.id}>
                    {row.measures[c.index] === null ? '' : measured(row.measures[c.index]!, c.unit)}
                  </td>
                ))}
                <td className="why">
                  {up && <span className="up">{up}</span>}
                  {down && <span className="down">{down}</span>}
                </td>
                {fit && <td className="number">{row.fit !== null && Math.round(row.fit * 100)}</td>}
              </tr>
            )
          })}
        </tbody>
      </table>
    </div>
  )
}
