import { useId, type ReactNode } from 'react'
import { Area, AreaChart, CartesianGrid, ResponsiveContainer, Tooltip, XAxis, YAxis } from 'recharts'
import { Activity, type LucideIcon, Radio, X } from 'lucide-react'
import type { Point } from './types'
import { time, number } from './format'

export function Card({ children, className = '' }: { children: ReactNode; className?: string }) { return <section className={'card ' + className}>{children}</section> }
export function CardHead({ title, subtitle, icon: Icon, action }: { title: string; subtitle?: string; icon?: LucideIcon; action?: ReactNode }) {
  return <div className="card-head"><div className="card-title">{Icon && <span className="small-icon"><Icon size={17} /></span>}<div><h2>{title}</h2>{subtitle && <p>{subtitle}</p>}</div></div>{action}</div>
}
export function Badge({ children, tone = 'neutral' }: { children: ReactNode; tone?: string }) { return <span className={'badge ' + tone}>{children}</span> }
export function Empty({ title = 'No readings available', children }: { title?: string; children?: ReactNode }) {
  return <div className="empty"><span className="empty-icon"><Radio size={20} /></span><strong>{title}</strong>{children && <p>{children}</p>}</div>
}
export function Stat({ label, value, note, icon: Icon }: { label: string; value: ReactNode; note?: ReactNode; icon?: LucideIcon }) {
  return <div className="stat"><div className="stat-label">{Icon && <Icon size={15} />}{label}</div><div className="stat-value">{value}</div>{note && <div className="stat-note">{note}</div>}</div>
}
export function Meter({ label, value, icon: Icon, detail, color = 'mint' }: { label: string; value: number | null; icon: LucideIcon; detail?: string; color?: string }) {
  return <div className="meter-row"><span className={'meter-icon ' + color}><Icon size={19} /></span><div className="meter-body"><div className="meter-label"><strong>{label}</strong><span>{number(value, 0, '%')}</span></div><div className="track"><i className={color} style={{ width: (value == null ? 0 : Math.min(100, Math.max(0, value))) + '%' }} /></div>{detail && <small>{detail}</small>}</div></div>
}
export function Gauge({ value, charging }: { value: number | null; charging: boolean }) {
  const id = useId().replace(/:/g, '')
  const circ = 2 * Math.PI * 61
  return <div className="gauge"><svg viewBox="0 0 144 144" aria-hidden="true"><defs><linearGradient id={id} x1="0" y1="1" x2="1" y2="0"><stop stopColor="#21a88e" /><stop offset="1" stopColor="#69ebbc" /></linearGradient></defs><circle cx="72" cy="72" r="61" fill="none" stroke="var(--track)" strokeWidth="9" /><circle cx="72" cy="72" r="61" fill="none" stroke={'url(#' + id + ')'} strokeWidth="9" strokeLinecap="round" strokeDasharray={circ} strokeDashoffset={circ * (1 - Math.min(100, Math.max(0, value ?? 0)) / 100)} transform="rotate(-90 72 72)" /></svg><div className="gauge-center"><strong>{value == null ? '—' : Math.round(value) + '%'}</strong><span>{charging ? 'Charging' : 'Charge level'}</span></div></div>
}
export type Metric = 'cpu' | 'memory' | 'gpu' | 'battery' | 'dischargeW' | 'chargeW' | 'temperature' | 'fullMwh' | 'designMwh' | 'healthPct'
const colors: Record<Metric, string> = { cpu: '#52dcb2', memory: '#64a7f5', gpu: '#ba94ff', battery: '#52dcb2', dischargeW: '#f1bd68', chargeW: '#52dcb2', temperature: '#f38a72', fullMwh: '#64a7f5', designMwh: '#ba94ff', healthPct: '#52dcb2' }
export const metricLabels: Record<Metric, string> = { cpu: 'CPU', memory: 'Memory', gpu: 'GPU', battery: 'Battery', dischargeW: 'Discharge', chargeW: 'Charge', temperature: 'Temperature', fullMwh: 'Full capacity', designMwh: 'Design capacity', healthPct: 'Battery health' }
export function Chart({ points, metrics, unit = '%' }: { points: Point[]; metrics: Metric[]; unit?: string }) {
  const id = useId().replace(/:/g, '')
  const has = points.some(p => metrics.some(k => p[k] != null))
  if (!has) return <div className="chart-empty"><Activity size={21} /><span>Collecting available readings</span></div>
  return <div className="chart"><ResponsiveContainer width="100%" height="100%"><AreaChart data={points} margin={{ top: 10, right: 10, left: -20, bottom: 0 }}>
    <defs>{metrics.map(k => <linearGradient key={k} id={id + k} x1="0" y1="0" x2="0" y2="1"><stop offset="0%" stopColor={colors[k]} stopOpacity={0.26} /><stop offset="100%" stopColor={colors[k]} stopOpacity={0.01} /></linearGradient>)}</defs>
    <CartesianGrid stroke="var(--border)" strokeDasharray="3 5" vertical={false} />
    <XAxis dataKey="timestamp" tickFormatter={time} tick={{ fill: 'var(--muted)', fontSize: 11 }} axisLine={false} tickLine={false} minTickGap={45} />
    <YAxis tick={{ fill: 'var(--muted)', fontSize: 11 }} axisLine={false} tickLine={false} domain={unit === '%' ? [0, metrics.includes('healthPct') ? 'auto' : 100] : ['auto', 'auto']} />
    <Tooltip labelFormatter={v => new Date(Number(v)).toLocaleString()} formatter={(v, key) => [number(Number(v), 1, ' ' + unit), metricLabels[key as Metric] ?? key]} contentStyle={{ background: 'var(--panel2)', border: '1px solid var(--border)', borderRadius: 10, color: 'var(--text)' }} />
    {metrics.map(k => <Area key={k} type="monotone" dataKey={k} stroke={colors[k]} strokeWidth={2} fill={'url(#' + id + k + ')'} connectNulls={false} isAnimationActive={false} dot={points.length === 1} />)}
  </AreaChart></ResponsiveContainer></div>
}
export function Toggle({ label, description, checked, onChange }: { label: string; description?: string; checked: boolean; onChange: (v: boolean) => void }) {
  return <label className="toggle-row"><span><strong>{label}</strong>{description && <small>{description}</small>}</span><input type="checkbox" checked={checked} onChange={e => onChange(e.target.checked)} /><span className="switch" aria-hidden="true" /></label>
}
export function Field({ label, children, hint }: { label: string; children: ReactNode; hint?: string }) { return <label className="field"><span>{label}</span>{children}{hint && <small>{hint}</small>}</label> }
export function Modal({ title, children, onClose, action }: { title: string; children: ReactNode; onClose: () => void; action?: ReactNode }) {
  return <div className="modal-backdrop" onMouseDown={onClose}><div className="modal" role="dialog" aria-modal="true" aria-label={title} onMouseDown={e => e.stopPropagation()}><div className="modal-head"><h2>{title}</h2><button className="icon-button" onClick={onClose} aria-label="Close"><X size={18} /></button></div><div className="modal-body">{children}</div><div className="modal-actions"><button className="button" onClick={onClose}>Cancel</button>{action}</div></div></div>
}
