import type { Snapshot } from './types'
export const unavailable = 'Unavailable'
export function number(v: number | null | undefined, digits = 0, suffix = ''): string {
  return v == null || !Number.isFinite(v) ? unavailable : v.toFixed(digits) + suffix
}
export function bytes(v: number | null | undefined): string {
  if (v == null || !Number.isFinite(v) || v < 0) return unavailable
  if (v >= 1073741824) return (v / 1073741824).toFixed(1) + ' GiB'
  if (v >= 1048576) return (v / 1048576).toFixed(0) + ' MiB'
  if (v >= 1024) return (v / 1024).toFixed(0) + ' KiB'
  return Math.round(v) + ' B'
}
export function duration(minutes: number | null | undefined): string {
  if (minutes == null || !Number.isFinite(minutes) || minutes < 0) return unavailable
  const m = Math.round(minutes)
  return m >= 60 ? Math.floor(m / 60) + 'h ' + (m % 60) + 'm' : m + 'm'
}
export function dateTime(t: number | null | undefined): string {
  return t == null ? '—' : new Date(t).toLocaleString([], { month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit' })
}
export function time(t: number): string { return new Date(t).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }) }
export function batteryRate(s: Snapshot): number | null {
  if (!s.batteries.length || s.batteries.some(b => b.rateW == null)) return null
  return s.batteries.reduce((sum, b) => sum + (b.rateW ?? 0), 0)
}
export function percent(used: number, total: number): number | null { return total > 0 ? Math.min(100, Math.max(0, used / total * 100)) : null }
export function energyCost(power: number, hours: number, price: number) {
  if (![power, hours, price].every(v => Number.isFinite(v) && v >= 0) || hours > 24) return null
  const daily = power * hours / 1000
  return { daily, monthly: daily * 30, yearly: daily * 365, cost: daily * 365 * price }
}
export function sortProcesses<T extends { name: string; cpu: number; memory: number; pid: number }>(items: T[], query: string, key: 'name' | 'cpu' | 'memory' | 'pid', descending: boolean): T[] {
  const q = query.trim().toLowerCase()
  return items.filter(p => p.name.toLowerCase().includes(q) || String(p.pid).includes(q)).sort((a, b) => {
    const x = a[key], y = b[key]
    const result = typeof x === 'string' && typeof y === 'string' ? x.localeCompare(y) : Number(x) - Number(y)
    return (descending ? -1 : 1) * result || a.pid - b.pid
  })
}
