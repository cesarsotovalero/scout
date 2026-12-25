import type { Measure, Range, Reason } from './api'

const whole = new Intl.NumberFormat('en', { maximumFractionDigits: 0 })
const one = new Intl.NumberFormat('en', { minimumFractionDigits: 1, maximumFractionDigits: 1 })

export function count(value: number): string {
  return whole.format(value)
}

/** An amount in kroner, in millions. Small amounts keep one decimal. */
export function millions(value: number | null): string {
  if (value === null) return ''
  const m = value / 1e6
  return Math.abs(m) < 10 ? one.format(m) : whole.format(m)
}

export function measured(value: number | null, unit: Measure['unit']): string {
  if (value === null) return 'not reported'
  if (unit === 'percent') return `${Math.abs(value) >= 100 ? whole.format(value) : one.format(value)}%`
  if (unit === 'years') return `${whole.format(value)} years`
  return `${value < 10 ? one.format(value) : whole.format(value)} m`
}

/** What a term of the score says, such as `Operating margin 14.2%`. */
export function reasonText(reason: Reason, measures: Measure[], sector: string): string {
  const measure = measures.find((m) => m.id === reason.input)
  return measure ? `${measure.label} ${measured(reason.value, measure.unit)}` : sector
}

export function rangeText({ min, max }: Range): string {
  if (min !== null && max !== null) return `${count(min)} to ${count(max)}`
  if (min !== null) return `at least ${count(min)}`
  return max === null ? 'any' : `at most ${count(max)}`
}

export function day(iso: string): string {
  return new Date(`${iso}T00:00:00Z`).toLocaleDateString('en-GB', {
    day: 'numeric',
    month: 'long',
    year: 'numeric',
    timeZone: 'UTC',
  })
}

/** The Norwegian register has all names in capitals. The Swedish one keeps them as the company writes them. */
export function companyName(name: string): string {
  const small = new Set(['og', 'i', 'på', 'av', 'for', 'the', 'of', 'and'])
  const asIs = new Set(['AS', 'ASA', 'SA', 'NUF', 'IT', 'II', 'III'])
  if (name !== name.toUpperCase() || / AB( |$)/.test(name)) return name
  return name
    .split(' ')
    .map((word, i) => {
      // Without a vowel it is an abbreviation, such as HGN.
      if (asIs.has(word) || !/[AEIOUYÆØÅÄÖ]/.test(word)) return word
      const lower = word.toLowerCase()
      return i > 0 && small.has(lower) ? lower : lower.replace(/(^|[-/.&(])(\p{L})/gu, (all) => all.toUpperCase())
    })
    .join(' ')
}

/** Companies type their own address into the register, so only web addresses become links. */
export function webAddress(website: string | null): string | null {
  if (!website) return null
  const url = URL.parse(/^https?:\/\//i.test(website) ? website : `https://${website}`)
  return url?.hostname.includes('.') ? url.href : null
}
