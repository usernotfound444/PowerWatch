import { describe, expect, it } from 'vitest'
import { bytes, duration, energyCost, number, percent, sortProcesses } from './format'
describe('display calculations', () => {
  it('preserves missing readings', () => { expect(number(null)).toBe('Unavailable'); expect(percent(1, 0)).toBeNull(); expect(duration(null)).toBe('Unavailable') })
  it('formats units', () => { expect(bytes(1073741824)).toBe('1.0 GiB'); expect(duration(125)).toBe('2h 5m') })
  it('calculates estimates', () => { expect(energyCost(100, 10, 0.2)).toEqual({ daily: 1, monthly: 30, yearly: 365, cost: 73 }); expect(energyCost(100, 25, 1)).toBeNull() })
  it('filters and sorts processes', () => {
    const p = [{ name: 'alpha', pid: 2, cpu: 4, memory: 1 }, { name: 'beta', pid: 3, cpu: 8, memory: 2 }]
    expect(sortProcesses(p, '', 'cpu', true)[0].name).toBe('beta')
    expect(sortProcesses(p, '2', 'name', false)).toHaveLength(1)
  })
})
