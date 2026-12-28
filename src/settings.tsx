import { useEffect, useState } from 'react'
import { Database, Download, Gauge, Laptop, Layers, Monitor, Palette, Play, RotateCcw, Save, ShieldCheck, SlidersHorizontal, Trash2, Upload, Zap } from 'lucide-react'
import type { PageProps } from './pages'
import type { Profile, Settings, View } from './types'
import { bytes } from './format'
import { Badge, Card, CardHead, Field, Modal, Toggle } from './ui'

type Confirm = { title: string; text: string; label: string; run: () => Promise<void> }
export function SettingsPage({ settings, save, call, notify, databaseBytes }: Pick<PageProps, 'settings' | 'save' | 'call' | 'notify'> & { databaseBytes: number }) {
  const [draft, setDraft] = useState<Settings>({ ...settings })
  const [confirm, setConfirm] = useState<Confirm | null>(null)
  const [busy, setBusy] = useState(false)
  const update = <K extends keyof Settings>(key: K, value: Settings[K]) => setDraft(d => ({ ...d, [key]: value }))
  const toggleItem = (key: 'widgets' | 'overlayMetrics', item: string, checked: boolean) => update(key, checked ? [...new Set([...draft[key], item])] : draft[key].filter(x => x !== item))
  const changed = JSON.stringify(draft) !== JSON.stringify(settings)
  const backup = async () => { if (await call<boolean>('backup_database')) notify('Backup saved') }
  const doConfirm = async () => {
    if (!confirm) return
    setBusy(true)
    try { await confirm.run() } finally { setBusy(false); setConfirm(null) }
  }
  return <><div className="settings-actions"><span>{changed ? 'You have unsaved changes' : 'Settings are saved locally'}</span><button className="button primary" disabled={!changed || busy} onClick={async () => { setBusy(true); if (await save(draft)) notify('Settings saved'); setBusy(false) }}><Save size={15} /> Save settings</button></div>
    <Card><CardHead title="Appearance" subtitle="Desktop display preferences" icon={Palette} /><Field label="Theme"><select value={draft.theme} onChange={e => update('theme', e.target.value)}><option value="dark">Dark</option><option value="light">Light</option><option value="system">System</option></select></Field>
      <h3 className="form-heading">Overview widgets</h3><div className="check-grid">{['battery', 'cpu', 'memory', 'gpu', 'power', 'storage', 'temperature'].map(k => <label className="check-line" key={k}><input type="checkbox" checked={draft.widgets.includes(k)} onChange={e => toggleItem('widgets', k, e.target.checked)} />{k[0].toUpperCase() + k.slice(1)}</label>)}</div></Card>
    <Card><CardHead title="Monitoring" subtitle="Sampling and hardware access" icon={SlidersHorizontal} /><div className="form-grid">
      <Field label="Sampling interval (seconds)" hint="2–300 seconds"><input type="number" min="2" max="300" value={draft.intervalSecs} onChange={e => update('intervalSecs', Number(e.target.value))} /></Field>
      <Field label="GPU polling interval (seconds)" hint="10–600 seconds"><input type="number" min="10" max="600" value={draft.gpuIntervalSecs} onChange={e => update('gpuIntervalSecs', Number(e.target.value))} /></Field></div>
      <Toggle label="GPU monitoring" description="Read Windows GPU counters and NVIDIA sensors when supported." checked={draft.gpuMonitoring} onChange={v => update('gpuMonitoring', v)} />
      <Toggle label="NVIDIA sensor polling" description="Enable NVML temperature, power and clock readings. Polling may wake the dedicated GPU." checked={draft.nvmlEnabled} onChange={v => update('nvmlEnabled', v)} />
      <Toggle label="Poll GPU on battery" description="Vendor polling can wake a dedicated GPU and increase power use." checked={draft.gpuOnBattery} onChange={v => update('gpuOnBattery', v)} />
      <Toggle label="Pause on battery" description="Stop sampling while the system is on battery power." checked={draft.pauseOnBattery} onChange={v => update('pauseOnBattery', v)} /></Card>
    <Card><CardHead title="Background and startup" subtitle="Monitoring continues after closing only when enabled" icon={Laptop} />
      <Toggle label="Background monitoring" description="Keep PowerWatch running in the system tray after closing the main window." checked={draft.background} onChange={v => update('background', v)} />
      <Toggle label="Minimize to tray" description="Requires background monitoring." checked={draft.minimizeToTray} onChange={v => update('minimizeToTray', v)} />
      <Toggle label="Start with Windows" description="Adds PowerWatch to your current user's startup applications." checked={draft.startWithWindows} onChange={v => update('startWithWindows', v)} /></Card>
    <Card><CardHead title="Alerts" subtitle="Informational thresholds and native notifications" icon={Zap} />
      <Toggle label="Windows notifications" description="Show native notifications for recorded alerts." checked={draft.notifications} onChange={v => update('notifications', v)} />
      <div className="form-grid">{([['lowBattery', 'Low battery (%)', 1, 100], ['chargeReminder', 'Charging reminder (%)', 1, 100], ['rapidDischargeW', 'Rapid discharge (W)', 1, 500], ['temperatureAlertC', 'Temperature alert (°C)', 20, 120]] as const).map(([k, label, min, max]) =>
        <Field key={k} label={label}><input type="number" min={min} max={max} value={draft[k]} onChange={e => update(k, Number(e.target.value))} /></Field>)}</div>
      <p className="notice">Charging reminders do not stop charging. Temperature thresholds are informational.</p></Card>
    <Card><CardHead title="Gaming overlay" subtitle="An optional always-on-top window" icon={Monitor} />
      <Toggle label="Allow overlay" description="Disable to prevent opening the overlay." checked={draft.overlayEnabled} onChange={v => update('overlayEnabled', v)} />
      <div className="check-grid">{['cpu', 'gpu', 'memory', 'temperature', 'battery', 'power'].map(k => <label key={k} className="check-line"><input type="checkbox" checked={draft.overlayMetrics.includes(k)} onChange={e => toggleItem('overlayMetrics', k, e.target.checked)} />{k.toUpperCase()}</label>)}</div></Card>
    <Card><CardHead title="Local data" subtitle="Retention, backups and history management" icon={Database} />
      <div className="form-grid"><Field label="Retention (days)"><input type="number" min="1" max="365" value={draft.retentionDays} onChange={e => update('retentionDays', Number(e.target.value))} /></Field>
        <Field label="Maximum database size (MiB)"><input type="number" min="16" max="1024" value={draft.maxDbMb} onChange={e => update('maxDbMb', Number(e.target.value))} /></Field></div>
      <p className="muted">Current database · {bytes(databaseBytes)}</p>
      <div className="button-row"><button className="button" onClick={() => void backup()}><Download size={15} /> Backup</button>
        <button className="button" onClick={() => setConfirm({ title: 'Restore a backup?', text: 'Restoring replaces the current local database. Make a backup first if you want to keep the existing history.', label: 'Choose backup', run: async () => {
          if (await call<boolean>('restore_database', { confirmed: true })) { const view = await call<View>('get_state'); if (view) setDraft(view.settings); notify('Backup restored') }
        } })}><Upload size={15} /> Restore</button>
        <button className="button danger" onClick={() => setConfirm({ title: 'Delete all history?', text: 'This permanently removes recorded samples, charging sessions, alerts and monitoring gaps.', label: 'Delete history', run: async () => {
          if (await call<void>('clear_history', { confirmed: true }) !== undefined) notify('History deleted')
        } })}><Trash2 size={15} /> Delete history</button></div></Card>
    <div className="button-row"><button className="button" onClick={() => setConfirm({ title: 'Restore default settings?', text: 'This resets monitoring preferences and removes PowerWatch from Windows startup if enabled. History is retained.', label: 'Restore defaults', run: async () => {
      const defaults = await call<Settings>('default_settings'); if (defaults && await save(defaults)) { setDraft(defaults); notify('Defaults restored') }
    } })}><RotateCcw size={15} /> Restore defaults</button></div>
    {confirm && <Modal title={confirm.title} onClose={() => setConfirm(null)} action={<button className="button primary" disabled={busy} onClick={() => void doConfirm()}>{confirm.label}</button>}><p>{confirm.text}</p></Modal>}
  </>
}

const presets = [
  ['Battery Saver', 15, 60, false, 'Lower polling frequency and disable GPU sampling.'],
  ['Balanced', 5, 30, true, 'General monitoring with moderate sampling.'],
  ['Performance', 3, 15, true, 'More frequent resource and GPU readings.'],
  ['Gaming', 2, 10, true, 'Fast resource sampling for active workloads.'],
  ['Study', 10, 60, false, 'Quiet monitoring for light workloads.'],
  ['Charging', 5, 60, false, 'Focus on charge status with reduced GPU polling.'],
] as const
export function ProfilesPage({ settings, save, call, notify }: Pick<PageProps, 'settings' | 'save' | 'call' | 'notify'>) {
  const [custom, setCustom] = useState<Profile[]>([]), [name, setName] = useState('')
  const refresh = async () => { const p = await call<Profile[]>('profiles'); if (p) setCustom(p) }
  useEffect(() => { void refresh() }, [])
  const apply = async (s: Settings) => { if (await save(s)) notify('Monitoring profile applied') }
  return <><Card><CardHead title="Monitoring profiles" subtitle="Profiles configure PowerWatch sampling preferences" icon={Gauge} />
    <div className="profile-grid">{presets.map(([label, interval, gpu, enabled, description]) => <div className="profile-tile" key={label}>
      <div className="detail-title"><strong>{label}</strong>{settings.profile === label && <Badge tone="green">Active</Badge>}</div><p>{description}</p>
      <small>{interval}s sampling · {enabled ? gpu + 's GPU' : 'GPU off'}</small>
      <button className="button" onClick={() => void apply({ ...settings, profile: label, intervalSecs: interval, gpuIntervalSecs: gpu, gpuMonitoring: enabled })}><Play size={14} /> Apply</button></div>)}</div>
    <p className="notice"><ShieldCheck size={16} /> Windows power plans are shown on the Power page. Profiles change PowerWatch preferences only.</p></Card>
    <Card><CardHead title="Custom profiles" subtitle="Save the current settings under a name" icon={Layers} />
      <div className="inline-form"><input aria-label="Profile name" placeholder="Profile name" maxLength={40} value={name} onChange={e => setName(e.target.value)} />
        <button className="button primary" disabled={!name.trim()} onClick={async () => { const result = await call<boolean>('save_profile', { name: name.trim(), settings }); if (result !== undefined) { setName(''); await refresh(); notify('Profile saved') } }}><Save size={15} /> Save profile</button></div>
      {custom.map(([label, cfg]) => <div className="profile-row" key={label}><strong>{label}</strong><div className="button-row"><button className="button" onClick={() => void apply({ ...cfg, profile: label, startWithWindows: settings.startWithWindows })}>Apply</button>
        <button className="button danger" onClick={async () => { await call('delete_profile', { name: label }); await refresh() }}><Trash2 size={14} /> Delete</button></div></div>)}</Card>
  </>
}
