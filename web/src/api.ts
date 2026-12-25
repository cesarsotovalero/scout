import { useEffect, useState } from 'react'

export interface Measure {
  id: string
  label: string
  unit: 'millions' | 'percent' | 'years'
  definition: string
}

export interface Named {
  id: string
  label: string
}

export interface About {
  as_of: string
  /** The sector of each company, best ranked first, as a position in `sectors`. */
  sector_by_rank: number[]
  embedded: number
  measures: Measure[]
  sectors: Named[]
  counties: Named[]
}

export interface Range {
  min: number | null
  max: number | null
}

export interface Screen {
  about: string
  sectors: string[]
  counties: string[]
  ranges: Record<string, Range>
}

export interface Reading {
  screen: Screen
  not_covered: string[]
  dropped: string[]
}

export interface Reason {
  input: string
  value: number | null
  from: number | null
  to: number | null
  points: number
}

export interface Row {
  id: string
  name: string
  industry_name: string
  sector: string
  municipality: string | null
  employees: number | null
  /** In the order of `About.measures`. */
  measures: (number | null)[]
  rank: number
  fit: number | null
  reasons: Reason[]
  /** Set if the company was sold lately. */
  deal: Deal | null
}

export interface Longlist {
  /** Places in the ranking of all companies that meet the conditions, also those not in `rows`. */
  matches: number[]
  rows: Row[]
}

export interface Year {
  end: string
  known_on: string
  currency: string
  group: boolean
  revenue: number | null
  operating_profit: number | null
  net_profit: number | null
  total_assets: number | null
  cash: number | null
  equity: number | null
  failed_checks: number
  report_url: string | null
}

export interface CompanyPage {
  id: string
  name: string
  industry_name: string
  activity: string
  municipality: string | null
  website: string | null
  employees: number | null
  founded: string | null
  years: Year[]
  ranking: Row | null
}

export interface Ranking {
  name: string
  auc: number | null
  auc_margin: number | null
  found: [number, number, number]
}

export interface Deal {
  notified: string
  company_id: string
  company: string
  buyer: string
  investor: string
  source: string
}

export interface Period {
  window: { as_of: string; until: string }
  companies: number
  deals: number
}

export interface Report {
  min_revenue: number
  training: Period
  test: Period
  rankings: Ranking[]
  /** What the ranking looks at, in the words of its reasons. */
  inputs: string[]
  deals: (Deal & { rank: number })[]
  missed: Deal[]
}

export async function ask<T>(path: string, body?: unknown, signal?: AbortSignal): Promise<T> {
  const response = await fetch(`/api${path}`, {
    signal,
    ...(body === undefined
      ? {}
      : { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) }),
  })
  if (!response.ok) {
    const answer: { error?: string } = await response.json().catch(() => ({}))
    throw new Error(answer.error ?? `The server answered ${response.status}.`)
  }
  return response.json()
}

export interface Answer<T> {
  data?: T
  error?: string
}

/** Asks again when the path or the body changes. The last answer stays until the next one is there. */
export function useAnswer<T>(path: string | null, body?: unknown): Answer<T> {
  const [answer, setAnswer] = useState<Answer<T>>({})
  const key = JSON.stringify(body)
  useEffect(() => {
    if (path === null) return
    const stop = new AbortController()
    ask<T>(path, key === undefined ? undefined : JSON.parse(key), stop.signal)
      .then((data) => setAnswer({ data }))
      .catch((error: Error) => {
        if (!stop.signal.aborted) setAnswer({ error: error.message })
      })
    return () => stop.abort()
  }, [path, key])
  return answer
}
