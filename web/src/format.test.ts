import { expect, test } from 'vitest'
import { companyName, measured, millions, rangeText, webAddress } from './format'

test('amounts read well at any size', () => {
  expect(millions(1_234_567_890)).toBe('1,235')
  expect(millions(4_560_000)).toBe('4.6')
  expect(millions(null)).toBe('')
  expect(measured(14.23, 'percent')).toBe('14.2%')
  expect(measured(1234.5, 'percent')).toBe('1,235%')
  expect(measured(null, 'percent')).toBe('not reported')
})

test('ranges say which side is open', () => {
  expect(rangeText({ min: 100, max: 1500 })).toBe('100 to 1,500')
  expect(rangeText({ min: null, max: 50 })).toBe('at most 50')
  expect(rangeText({ min: 0, max: null })).toBe('at least 0')
})

test('names in capitals become readable', () => {
  expect(companyName('RØR OG VARME BERGEN AS')).toBe('Rør og Varme Bergen AS')
  expect(companyName('NOR-TEKSTIL VVS AS')).toBe('Nor-Tekstil VVS AS')
  expect(companyName('HGN ELEKTRO AS')).toBe('HGN Elektro AS')
  expect(companyName('eSmart Systems AS')).toBe('eSmart Systems AS')
  expect(companyName('NPI 2 AB')).toBe('NPI 2 AB')
})

test('only web addresses become links', () => {
  expect(webAddress('www.example.no')).toBe('https://www.example.no/')
  expect(webAddress('javascript:alert(1)')).toBeNull()
  expect(webAddress('post at example')).toBeNull()
  expect(webAddress(null)).toBeNull()
})
