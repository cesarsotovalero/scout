import { Link } from 'react-router'
import { type Ranking, type Report, useAnswer } from './api'
import { useAbout } from './about'
import { companyName, count, day } from './format'

const TOP = [100, 500, 1000]

export function Backtest() {
  const { measures } = useAbout()
  const { data, error } = useAnswer<Report>('/backtest')
  if (error) return <p className="problem">{error}</p>
  if (!data) return null
  const { test, training, rankings, deals } = data
  const scorecard = rankings[0]!
  const year = test.window.until.slice(0, 4)
  return (
    <>
      <title>Does it work? Scout</title>
      <h1>
        Of {count(test.deals)} companies that private equity bought in {year}, {count(scorecard.found[2])} were among the
        first {count(TOP[2]!)} of {count(test.companies)}.
      </h1>
      <p>
        The ranking was made with the accounts known on {day(test.window.as_of)}. It had learned from {count(training.deals)}{' '}
        deals of the year before, and saw nothing of {year}.
      </p>
      <Strip report={data} />
      <h2>Compared with simple rules</h2>
      <Rankings rankings={rankings} report={data} />
      <p>
        The scorecard could look at {count(measures.length + 1)} things. With the deals of {training.window.until.slice(0, 4)} it kept
        only what helped: {data.inputs.join(' and ').toLowerCase()}.
      </p>
      <h2>The deals</h2>
      <p>
        A private equity firm bought each of these, itself or through a company it owns. Buyers notify the competition authority if the turnover of both sides is large enough. Only companies with a revenue of{' '}
        {count(data.min_revenue)} million kroner or more are ranked here, because smaller deals leave no public notice.
        {data.missed.length > 0 &&
          ` ${count(data.missed.length)} more deals are left out, because the company has fewer than 20 employees, or because its last known accounts showed less revenue.`}
      </p>
      <div className="scroll">
        <table className="rows">
          <thead>
            <tr>
              <th scope="col" className="number">Rank</th>
              <th scope="col">Company</th>
              <th scope="col">Bought by</th>
              <th scope="col">Notified</th>
            </tr>
          </thead>
          <tbody>
            {deals.map((d) => (
              <tr key={d.company_id + d.notified}>
                <td className="number">{count(d.rank)}</td>
                <th scope="row"><Link to={`/companies/${d.company_id}`}>{companyName(d.company)}</Link></th>
                <td>{d.buyer}<small>{d.investor}</small></td>
                <td><a href={d.source}>{day(d.notified)}</a></td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </>
  )
}

/** Every deal at its rank, those with the same rank on top of each other. A useless ranking would spread them evenly. */
function Strip({ report }: { report: Report }) {
  const total = report.test.companies
  const x = (rank: number) => 1000 - (rank / total) * 1000
  return (
    <figure className="strip">
      <svg viewBox="0 0 1000 90" preserveAspectRatio="none" role="img" aria-label="The rank of each company that was bought">
        <rect x={x(1000)} width={1000 - x(1000)} height="90" className="first" />
        {report.deals.map((d, i) => {
          const y = 84 - 13 * (i - report.deals.findIndex((other) => other.rank === d.rank))
          return (
            <line key={d.company_id + d.notified} x1={x(d.rank)} x2={x(d.rank)} y1={y} y2={y - 10} vectorEffect="non-scaling-stroke">
              <title>{`${companyName(d.company)}, rank ${count(d.rank)}`}</title>
            </line>
          )
        })}
      </svg>
      <figcaption>
        <span>Last</span>
        <span>Each mark is a company that was bought. The first 1,000 are shaded.</span>
        <span>First</span>
      </figcaption>
    </figure>
  )
}

function Rankings({ rankings, report }: { rankings: Ranking[]; report: Report }) {
  const { companies, deals } = report.test
  return (
    <div className="scroll">
      <table className="rows">
        <thead>
          <tr>
            <th scope="col">Ranking</th>
            <th scope="col" className="number">Right order</th>
            {TOP.map((top) => (
              <th scope="col" className="number" key={top}>Found in the first {count(top)}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rankings.map((r) => (
            <tr key={r.name}>
              <th scope="row">{r.name}</th>
              <td className="number">
                {r.auc === null ? '' : `${(r.auc * 100).toFixed(0)}%`}
                <small>{r.auc_margin !== null && `± ${(r.auc_margin * 100).toFixed(0)}`}</small>
              </td>
              {r.found.map((found, i) => (
                <td className="number" key={TOP[i]}>{count(found)}</td>
              ))}
            </tr>
          ))}
          <tr>
            <th scope="row">Chance</th>
            <td className="number">50%</td>
            {TOP.map((top) => (
              <td className="number" key={top}>{count((deals * top) / companies)}</td>
            ))}
          </tr>
        </tbody>
      </table>
      <p className="note">
        Right order: how often a company that was bought ranks above one that was not, with a 95% interval. Companies with
        the same score share their places.
      </p>
    </div>
  )
}
