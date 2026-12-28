import { useMemo, useState } from 'react'
import { Activity, AlertTriangle, ArrowDownUp, Battery, BatteryCharging, BatteryFull, Cpu, Download, Fan, Gauge as GaugeIcon, HardDrive, History, Info, Layers, MemoryStick, Monitor, Plug, Search, ShieldCheck, Thermometer, TrendingDown, Zap } from 'lucide-react'
import type { Activity as Events, Battery as BatteryType, Point, Process, Settings, Snapshot } from './types'
import { batteryRate, bytes, dateTime, duration, energyCost, number, percent, sortProcesses } from './format'
import { Badge, Card, CardHead, Chart, Empty, Field, Gauge, Meter, Stat, type Metric } from './ui'

export type Call = <T>(cmd: string, args?: Record<string, unknown>) => Promise<T | undefined>
export type Page = 'Overview' | 'Battery' | 'Power' | 'CPU' | 'GPU' | 'Memory' | 'Storage' | 'Thermals' | 'Diagnostics' | 'Drain analysis' | 'History' | 'Alerts' | 'Profiles' | 'Reports' | 'Settings'
export interface PageProps { s: Snapshot; settings: Settings; points: Point[]; events: Events; navigate: (p: Page) => void; call: Call; save: (s: Settings) => Promise<boolean>; notify: (s: string) => void }
const total = (b: BatteryType[], k: 'designMwh' | 'fullMwh' | 'remainingMwh') => b.length && b.every(v => v[k] != null) ? b.reduce((n, v) => n + (v[k] ?? 0), 0) : null
const health = (s: Snapshot) => { const d = total(s.batteries, 'designMwh'), f = total(s.batteries, 'fullMwh'); return d && f != null ? f / d * 100 : null }
const state = (s: Snapshot) => s.batteries.some(b => b.charging) ? 'Charging' : s.batteries.some(b => b.discharging) ? 'Discharging' : s.acConnected ? 'On AC power' : s.batteryPct == null ? 'No battery detected' : 'Idle'
const gpuValue = (s: Snapshot) => s.gpuEnginePct ?? s.gpus.find(g => g.utilization != null)?.utilization ?? null
const gpuTemp = (s: Snapshot) => s.gpus.find(g => g.temperatureC != null)?.temperatureC ?? null
const rateText = (s: Snapshot) => { const r = batteryRate(s); return r == null ? 'Unavailable' : number(Math.abs(r), 1, ' W') }
function LinkButton({ children, onClick }: { children: React.ReactNode; onClick: () => void }) { return <button className="text-button" onClick={onClick}>{children} <span>→</span></button> }

export function Overview({ s, settings, points, navigate, events }: PageProps) {
  const [metric, setMetric] = useState<Metric>('cpu')
  const w = (name: string) => settings.widgets.includes(name)
  const memory = percent(s.memoryUsed, s.memoryTotal)
  const charging = s.batteries.some(b => b.charging)
  const h = health(s)
  const metrics: Metric[] = ['cpu', 'memory', 'gpu', 'battery']
  return <>
    <div className="overview-grid">
      {w('battery') && <Card className="power-card">
        <CardHead title="Battery status" subtitle="Current power source" icon={BatteryCharging} action={<Badge tone={charging || s.acConnected ? 'green' : 'neutral'}><span className="dot" />{state(s)}</Badge>} />
        <div className="battery-main"><Gauge value={s.batteryPct} charging={charging} /><div className="battery-stats">
          <Stat label="Battery health" value={number(h, 1, '%')} note="Reported capacity ratio" />
          <Stat label="Time remaining" value={s.runtime ? duration(s.runtime.smoothMinutes) : '—'} note={s.runtime ? 'Estimated runtime' : charging ? 'Available on discharge' : 'Collecting discharge data'} />
        </div></div>
        <div className="card-footer"><span><Plug size={15} />{s.acConnected == null ? 'AC status unavailable' : s.acConnected ? 'AC connected' : 'Battery power'}</span>{w('power') && <span><Zap size={15} />{rateText(s)} <em>{batteryRate(s) == null ? '' : (batteryRate(s) ?? 0) > 0 ? 'charge rate' : 'battery rate'}</em></span>}</div>
      </Card>}
      <Card className="load-card"><CardHead title="System load" subtitle="Live resource utilization" icon={Activity} />
        <div className="meters">{w('cpu') && <Meter label="CPU" value={s.cpu} icon={Cpu} color="mint" detail={s.inventory.logicalCores + ' logical processors'} />}
          {w('memory') && <Meter label="Memory" value={memory} icon={MemoryStick} color="blue" detail={bytes(s.memoryUsed) + ' / ' + bytes(s.memoryTotal)} />}
          {w('gpu') && <Meter label="GPU engines" value={gpuValue(s)} icon={Monitor} color="violet" detail={gpuValue(s) == null ? 'Sensor unavailable or disabled' : 'Busiest reported engine'} />}</div>
      </Card>
    </div>
    <div className="overview-grid lower-grid">
      <Card className="timeline-card"><CardHead title="Resource timeline" subtitle="Observed readings · last hour" icon={TrendingDown} />
        <div className="chart-tabs">{metrics.map(k => <button key={k} className={metric === k ? 'selected' : ''} onClick={() => setMetric(k)}>{k === 'cpu' ? 'CPU' : k === 'memory' ? 'Memory' : k === 'gpu' ? 'GPU' : 'Battery'}</button>)}</div>
        <Chart points={points} metrics={[metric]} /><div className="chart-caption"><span className="dot" /> Local history <LinkButton onClick={() => navigate('History')}>View history</LinkButton></div>
      </Card>
      <Card className="hardware-card"><CardHead title="Hardware at a glance" subtitle="Detected on this device" icon={Layers} />
        <div className="hardware-list">
          <button onClick={() => navigate('CPU')}><span className="hardware-icon"><Cpu size={17} /></span><span><small>Processor</small><strong>{s.inventory.cpu}</strong></span></button>
          <button onClick={() => navigate('GPU')}><span className="hardware-icon"><Monitor size={17} /></span><span><small>Graphics</small><strong>{s.gpus.map(g => g.name).join(' · ') || 'Detection in progress'}</strong></span></button>
          <button onClick={() => navigate('Memory')}><span className="hardware-icon"><MemoryStick size={17} /></span><span><small>Memory</small><strong>{bytes(s.memoryTotal)} usable</strong></span></button>
          {w('storage') && <button onClick={() => navigate('Storage')}><span className="hardware-icon"><HardDrive size={17} /></span><span><small>Storage</small><strong>{s.drives.filter(d => d.mount).length} mounted volume(s)</strong></span></button>}
        </div>
      </Card>
    </div>
    {w('temperature') && <Card><CardHead title="Available temperatures" icon={Thermometer} /><div className="detail-grid">
      {[...s.gpus.map(g => ({ name: g.name, value: g.temperatureC })), ...s.batteries.map(b => ({ name: b.name, value: b.temperatureC })), ...s.drives.filter(d => !d.mount).map(d => ({ name: d.name, value: d.temperatureC }))].map((v, i) => <Stat key={i} label={v.name} value={number(v.value, 1, ' °C')} />)}
      {!s.gpus.length && !s.batteries.length && !s.drives.length && <Stat label="Sensors" value="Unavailable" />}</div></Card>}
    <Card className="insight-card"><CardHead title="Health insights" subtitle="Evidence from current readings" icon={ShieldCheck} action={<LinkButton onClick={() => navigate('Diagnostics')}>All diagnostics</LinkButton>} />
      {s.findings.length ? <div className="insight-line"><AlertTriangle size={18} /><span><strong>{s.findings[0].title}</strong><small>{s.findings[0].observation}</small></span></div> :
        <div className="insight-line good"><ShieldCheck size={19} /><span><strong>No current findings</strong><small>Available readings have not triggered a diagnostic rule.</small></span></div>}
      {events[1][0] && <p className="notice"><AlertTriangle size={15} /> Latest alert · {events[1][0].message} <LinkButton onClick={() => navigate('Alerts')}>View alerts</LinkButton></p>}
    </Card>
    <Card><CardHead title="Resource leaders" subtitle="Processes with the highest current CPU usage" icon={Layers} />
      <div className="cap-list">{[...s.processes].sort((a, b) => b.cpu - a.cpu).slice(0, 3).map(p => <div key={p.pid}><strong>{p.name}</strong><span>{number(p.cpu, 1, '%')} · {bytes(p.memory)}</span></div>)}</div>
      <LinkButton onClick={() => navigate('Memory')}>View processes</LinkButton></Card>
  </>
}
export function BatteryPage({ s, points, events }: PageProps) {
  const [capacityMetric, setCapacityMetric] = useState<'capacity' | 'health'>('capacity')
  return <><div className="stats-grid"><Stat label="Charge level" value={number(s.batteryPct, 0, '%')} note={state(s)} icon={Battery} /><Stat label="Reported health" value={number(health(s), 1, '%')} note="Full ÷ design capacity" icon={ShieldCheck} /><Stat label="Battery rate" value={rateText(s)} note="Battery class driver" icon={Zap} /><Stat label="Runtime estimate" value={s.runtime ? duration(s.runtime.smoothMinutes) : '—'} note={s.runtime ? duration(s.runtime.lowMinutes) + ' – ' + duration(s.runtime.highMinutes) : 'Insufficient discharge data'} icon={History} /></div>
    <Card><CardHead title="Charge history" subtitle="Observed battery percentage · last hour" icon={BatteryCharging} /><Chart points={points} metrics={['battery']} />
      {s.runtime && <p className="notice"><Info size={16} /> Short-term runtime estimate · {duration(s.runtime.shortMinutes)}. Estimates vary with workload.</p>}</Card>
    <Card><CardHead title="Capacity history" subtitle="Reported capacity and estimated health · last hour" icon={History} />
      <div className="chart-tabs"><button className={capacityMetric === 'capacity' ? 'selected' : ''} onClick={() => setCapacityMetric('capacity')}>Capacity</button><button className={capacityMetric === 'health' ? 'selected' : ''} onClick={() => setCapacityMetric('health')}>Health</button></div>
      <Chart points={points} metrics={capacityMetric === 'capacity' ? ['fullMwh', 'designMwh'] : ['healthPct']} unit={capacityMetric === 'capacity' ? 'mWh' : '%'} /></Card>
    <Card><CardHead title="Battery details" subtitle="Firmware-reported measurements" icon={BatteryFull} />
      {!s.batteries.length ? <Empty title="Battery details unavailable">This device may be a desktop or may restrict battery queries.</Empty> : s.batteries.map(b => <div className="detail-block" key={b.name}>
        <div className="detail-title"><h3>{b.name}</h3><Badge tone={b.charging ? 'green' : 'neutral'}>{b.charging ? 'Charging' : b.discharging ? 'Discharging' : 'Idle'}</Badge></div>
        <div className="detail-grid"><Stat label="Design capacity" value={b.designMwh == null ? 'Unavailable' : number(b.designMwh / 1000, 2, ' Wh')} /><Stat label="Full-charge capacity" value={b.fullMwh == null ? 'Unavailable' : number(b.fullMwh / 1000, 2, ' Wh')} /><Stat label="Remaining energy" value={b.remainingMwh == null ? 'Unavailable' : number(b.remainingMwh / 1000, 2, ' Wh')} />
          <Stat label={b.healthPct != null && b.healthPct > 100 ? 'Above design capacity' : 'Estimated wear'} value={b.healthPct == null ? 'Unavailable' : number(Math.abs(100 - b.healthPct), 1, '%')} note="Relative to design capacity" /><Stat label="Voltage" value={b.voltageMv == null ? 'Unavailable' : number(b.voltageMv / 1000, 2, ' V')} /><Stat label="Lifetime cycles" value={number(b.cycles)} note="Firmware reported" />
          <Stat label="Chemistry" value={b.chemistry ?? 'Unavailable'} /><Stat label="Manufacturer" value={b.manufacturer ?? 'Unavailable'} /><Stat label="Temperature" value={number(b.temperatureC, 1, ' °C')} /></div>
      </div>)}
      <p className="notice"><Info size={16} /> Capacity estimates can vary. Values above 100% may reflect reporting or manufacturing variation.</p>
    </Card><Sessions events={events} /></>
}
function Sessions({ events }: { events: Events }) {
  return <Card><CardHead title="Charging sessions" subtitle="Observed sessions while PowerWatch was monitoring" icon={BatteryCharging} />
    {!events[0].length ? <Empty title="No charging sessions recorded">Sessions appear after charging is observed.</Empty> :
      <div className="table-wrap"><table><thead><tr><th>Started</th><th>Ended</th><th>Charge</th><th>Duration</th><th>Status</th></tr></thead><tbody>{events[0].slice(0, 50).map((v, i) => <tr key={i}><td>{dateTime(v.start)}</td><td>{dateTime(v.end)}</td><td>{number(v.initial, 0, '%')} → {number(v.finalPct, 0, '%')}</td><td>{v.end == null ? 'Ongoing' : duration((v.end - v.start) / 60000)}</td><td>{v.complete ? 'Completed' : v.end == null ? 'Ongoing' : 'Partial'}</td></tr>)}</tbody></table></div>}
    <p className="notice"><Info size={16} /> Observed sessions do not represent firmware lifetime cycle count.</p></Card>
}
export function PowerPage({ s, points }: PageProps) {
  const [power, setPower] = useState('60'), [hours, setHours] = useState('6'), [price, setPrice] = useState('0.15'), [currency, setCurrency] = useState('USD')
  const cost = energyCost(Number(power), Number(hours), Number(price))
  let energy = 0, covered = 0
  for (let i = 1; i < points.length; i++) {
    const a = points[i - 1], b = points[i], seconds = (b.timestamp - a.timestamp) / 1000
    if (a.dischargeW != null && b.dischargeW != null && seconds > 0 && seconds <= 60) { energy += (a.dischargeW + b.dischargeW) / 2 * seconds / 3600; covered += seconds }
  }
  const gpuPower = s.gpus.find(g => g.powerW != null)?.powerW
  return <><div className="stats-grid"><Stat label="Battery rate" value={rateText(s)} note={state(s)} icon={Battery} /><Stat label="GPU power" value={number(gpuPower, 1, ' W')} note="NVML reported" icon={Monitor} /><Stat label="CPU package power" value="Unavailable" note="No supported source" icon={Cpu} /><Stat label="Wall power" value="Unavailable" note="External meter required" icon={Plug} /></div>
    <Card><CardHead title="Windows power plan" subtitle="Read from Windows power management" icon={GaugeIcon} /><div className="detail-grid"><Stat label="Active plan" value={s.inventory.powerPlan ?? 'Unavailable'} /><Stat label="Available plans" value={s.inventory.powerPlans.join(' · ') || 'Unavailable'} /></div></Card>
    <Card><CardHead title="Observed session energy" subtitle="Battery discharge since monitoring started" icon={Zap} /><div className="detail-grid"><Stat label="Estimated discharge energy" value={number(s.sessionDischargeWh, 2, ' Wh')} /><Stat label="Covered time" value={duration(s.sessionCoverageSecs / 60)} /></div>
      <p className="notice"><Info size={16} /> Consecutive valid readings are integrated. Charging periods and gaps are excluded.</p></Card>
    <Card><CardHead title="Battery power trend" subtitle="Watts · last hour" icon={Zap} /><Chart points={points} metrics={['dischargeW', 'chargeW']} unit="W" />
      <p className="notice"><Info size={16} /> {covered ? 'Estimated observed discharge ' + number(energy, 2, ' Wh') + ' across ' + duration(covered / 60) + ' of covered intervals.' : 'Discharge energy requires consecutive valid battery readings.'} Gaps are excluded.</p></Card>
    <Card><CardHead title="Electricity cost calculator" subtitle="Educational estimates from your assumptions" icon={GaugeIcon} />
      <div className="form-grid"><Field label="Average system power (W)"><input type="number" min="0" value={power} onChange={e => setPower(e.target.value)} /></Field>
        <Field label="Daily operating hours"><input type="number" min="0" max="24" value={hours} onChange={e => setHours(e.target.value)} /></Field>
        <Field label="Price per kWh"><input type="number" min="0" step="0.01" value={price} onChange={e => setPrice(e.target.value)} /></Field>
        <Field label="Currency"><select value={currency} onChange={e => setCurrency(e.target.value)}>{['USD', 'INR', 'EUR', 'GBP', 'CAD', 'AUD', 'JPY'].map(c => <option key={c}>{c}</option>)}</select></Field></div>
      {cost ? <div className="stats-grid inset-stats"><Stat label="Daily energy" value={number(cost.daily, 2, ' kWh')} /><Stat label="Monthly energy" value={number(cost.monthly, 1, ' kWh')} note="30 days" /><Stat label="Annual energy" value={number(cost.yearly, 1, ' kWh')} note="365 days" /><Stat label="Annual cost" value={new Intl.NumberFormat(undefined, { style: 'currency', currency }).format(cost.cost)} /></div> : <p className="notice">Enter valid nonnegative values and at most 24 daily hours.</p>}</Card></>
}
function ProcessTable({ processes }: { processes: Process[] }) {
  const [query, setQuery] = useState(''), [key, setKey] = useState<'name' | 'cpu' | 'memory' | 'pid'>('cpu'), [desc, setDesc] = useState(true)
  const [limit, setLimit] = useState(50)
  const rows = useMemo(() => sortProcesses(processes, query, key, desc), [processes, query, key, desc])
  const sort = (k: typeof key) => { if (k === key) setDesc(!desc); else { setKey(k); setDesc(k !== 'name') } }
  return <Card><CardHead title="Running processes" subtitle="CPU is normalized to total system capacity" icon={Layers} />
    <div className="search-box"><Search size={16} /><input aria-label="Search processes" placeholder="Search name or process ID" value={query} onChange={e => { setQuery(e.target.value); setLimit(50) }} /></div>
    <div className="table-wrap"><table><thead><tr>{([['name', 'Process'], ['pid', 'PID'], ['cpu', 'CPU'], ['memory', 'Memory']] as const).map(([k, label]) => <th key={k}><button onClick={() => sort(k)}>{label} <ArrowDownUp size={12} /></button></th>)}<th>Disk / sample</th><th>GPU engine</th></tr></thead>
      <tbody>{rows.slice(0, limit).map(p => <tr key={p.pid + ':' + p.startTime}><td>{p.name}</td><td>{p.pid}</td><td>{number(p.cpu, 1, '%')}</td><td>{bytes(p.memory)}</td><td>{bytes(p.readBytes + p.writtenBytes)}</td><td>{number(p.gpu, 1, '%')}</td></tr>)}</tbody></table></div>
    {!rows.length && <Empty title="No matching processes" />}{rows.length > limit && <button className="button" onClick={() => setLimit(limit + 100)}>Show more</button>}
    <p className="notice"><Info size={16} /> Working sets can include shared pages. GPU values show the busiest sampled engine where available.</p></Card>
}
export function CpuPage({ s, points }: PageProps) {
  return <><div className="stats-grid"><Stat label="CPU utilization" value={number(s.cpu, 1, '%')} icon={Cpu} /><Stat label="Logical processors" value={s.inventory.logicalCores} note={s.inventory.physicalCores == null ? 'Physical cores unavailable' : s.inventory.physicalCores + ' physical cores'} /><Stat label="Reported frequency" value={number(s.frequencyMhz, 0, ' MHz')} /><Stat label="Threads" value={number(s.threadCount)} note={s.processCount + ' processes'} /></div>
    <Card><CardHead title="CPU utilization" subtitle={s.inventory.cpu} icon={Activity} /><Chart points={points} metrics={['cpu']} /></Card>
    <Card><CardHead title="Logical processors" subtitle="Current utilization by processor" icon={Cpu} /><div className="core-grid">{s.cores.map((v, i) => <div key={i}><small>CPU {i}</small><strong>{number(v, 0, '%')}</strong><div className="track"><i className="mint" style={{ width: v + '%' }} /></div></div>)}</div></Card><ProcessTable processes={s.processes} /></>
}
export function GpuPage({ s, navigate }: PageProps) {
  return <><div className="stats-grid"><Stat label="GPU engine utilization" value={number(s.gpuEnginePct, 1, '%')} note="Busiest Windows engine" icon={Monitor} /><Stat label="Last GPU sample" value={dateTime(s.gpuSampleAt)} note="Polling follows GPU settings" /><Stat label="Reported temperature" value={number(gpuTemp(s), 1, ' °C')} icon={Thermometer} /></div>
    {s.gpus.length ? s.gpus.map((g, i) => <Card key={g.name + i}><CardHead title={g.name} subtitle={g.vendor + ' graphics'} icon={Monitor} /><div className="detail-grid">
      <Stat label="Utilization" value={number(g.utilization, 0, '%')} /><Stat label="Temperature" value={number(g.temperatureC, 1, ' °C')} /><Stat label="Power" value={number(g.powerW, 1, ' W')} />
      <Stat label="Dedicated memory used" value={bytes(g.dedicatedMemoryUsed ?? g.memoryUsed)} note={g.memoryTotal == null ? undefined : bytes(g.memoryTotal) + ' total'} /><Stat label="Shared memory used" value={bytes(g.sharedMemoryUsed)} /><Stat label="Graphics clock" value={number(g.clockMhz, 0, ' MHz')} /><Stat label="Driver" value={g.driver ?? 'Unavailable'} /><Stat label="Fan speed" value={number(g.fanPct, 0, '%')} />
    </div></Card>) : <Card><Empty title="Graphics inventory unavailable">Windows inventory is still collecting or the device does not expose it.</Empty></Card>}
    <p className="notice"><Info size={16} /> NVIDIA sensor polling is disabled on battery by default to reduce wakeups. <LinkButton onClick={() => navigate('Settings')}>GPU settings</LinkButton></p></>
}
export function MemoryPage({ s, points }: PageProps) {
  return <><div className="stats-grid"><Stat label="Physical memory" value={bytes(s.memoryTotal)} icon={MemoryStick} /><Stat label="Used" value={bytes(s.memoryUsed)} note={number(percent(s.memoryUsed, s.memoryTotal), 1, '%')} /><Stat label="Available" value={bytes(s.memoryAvailable)} /><Stat label="Committed" value={bytes(s.committedBytes)} note={s.commitLimit == null ? undefined : bytes(s.commitLimit) + ' limit'} /></div>
    <Card><CardHead title="Memory utilization" subtitle="Physical memory used · last hour" icon={Activity} /><Chart points={points} metrics={['memory']} /></Card>
    <Card><CardHead title="Memory accounting" icon={MemoryStick} /><div className="detail-grid"><Stat label="System cache" value={bytes(s.cachedBytes)} /><Stat label="Swap capacity" value={bytes(s.swapTotal)} /><Stat label="Swap used" value={bytes(s.swapUsed)} /></div>
      <p className="notice"><Info size={16} /> Available memory includes reclaimable pages. Cached memory can be reused. Process working sets may share pages.</p></Card><ProcessTable processes={s.processes} /></>
}
export function StoragePage({ s }: PageProps) {
  const volumes = s.drives.filter(d => d.mount), physical = s.drives.filter(d => !d.mount)
  return <><Card><CardHead title="Mounted volumes" subtitle="Capacity reported by Windows" icon={HardDrive} />{volumes.length ? volumes.map(d => <div className="detail-block" key={d.mount}>
    <div className="detail-title"><h3>{d.mount} {d.name}</h3><Badge>{d.fileSystem}</Badge></div><Meter label="Used space" value={percent(d.total - d.available, d.total)} icon={HardDrive} color="blue" detail={bytes(d.available) + ' free of ' + bytes(d.total)} /></div>) : <Empty />}</Card>
    <Card><CardHead title="Physical devices" subtitle="Windows Storage Management readings" icon={Layers} />{physical.length ? physical.map((d, i) => <div className="detail-block" key={i}><div className="detail-title"><h3>{d.name}</h3><Badge tone={d.health === 'Healthy' ? 'green' : 'neutral'}>{d.health || 'Health unavailable'}</Badge></div>
      <div className="detail-grid"><Stat label="Capacity" value={bytes(d.total)} /><Stat label="Media" value={d.kind || 'Unavailable'} /><Stat label="Interface" value={d.interface || 'Unavailable'} /><Stat label="Temperature" value={number(d.temperatureC, 0, ' °C')} /></div></div>) : <Empty title="Device health unavailable">Storage Management may require additional permissions or device support.</Empty>}
      <p className="notice"><Info size={16} /> A healthy status cannot guarantee that a drive will not fail.</p></Card></>
}
export function ThermalPage({ s, points }: PageProps) {
  const sensors = [...s.gpus.map(g => ({ name: g.name, temp: g.temperatureC, source: 'NVIDIA NVML where supported' })),
    ...s.batteries.map(b => ({ name: b.name, temp: b.temperatureC, source: 'Windows battery class' })),
    ...s.drives.filter(d => !d.mount).map(d => ({ name: d.name, temp: d.temperatureC, source: 'Windows Storage Management' }))]
  return <><Card><CardHead title="Temperature sensors" subtitle="Only supported sources are shown" icon={Thermometer} /><div className="detail-grid">
    {sensors.map((v, i) => <Stat key={i} label={v.name} value={number(v.temp, 1, ' °C')} note={v.source} />)}<Stat label="CPU package" value="Unavailable" note="No supported sensor interface" /></div>
    <p className="notice"><Fan size={16} /> Fan speed is shown on the GPU page when NVML exposes it. Thermal protection remains controlled by the device.</p></Card>
    <Card><CardHead title="Temperature trend" subtitle="Highest available sensor · last hour" icon={Activity} /><Chart points={points} metrics={['temperature']} unit="°C" /></Card></>
}
export function DiagnosticsPage({ s, settings, navigate }: PageProps) {
  return <><Card><CardHead title="Diagnostic findings" subtitle="Observations with supporting measurements" icon={ShieldCheck} />
    {s.findings.length ? s.findings.map((f, i) => <div className="finding" key={i}><div className="detail-title"><h3>{f.title}</h3><Badge tone={f.severity === 'warning' ? 'amber' : 'neutral'}>{f.severity}</Badge></div><p><strong>{f.observation}</strong></p><p>{f.explanation}</p><p><strong>Suggested step</strong> · {f.action}</p><small>Source · {f.source}</small><small>Limit · {f.limitation}</small></div>) :
      <Empty title="No current findings">Available readings have not triggered a diagnostic rule.</Empty>}</Card>
    <Card><CardHead title="Hardware capabilities" subtitle="Availability depends on drivers and settings" icon={Layers} /><div className="cap-list">{s.inventory.capabilities.map(c => <div key={c.name}><span><strong>{c.name}</strong><small>{c.source}</small></span><Badge tone={c.available ? 'green' : 'neutral'}>{c.available ? 'Available' : 'Unavailable'}</Badge></div>)}</div>
    <p className="notice"><Info size={16} /> GPU polling is {settings.gpuMonitoring ? 'enabled' : 'disabled'}. <LinkButton onClick={() => navigate('Settings')}>Review settings</LinkButton></p></Card></>
}
export function DrainPage({ s, points, navigate }: PageProps) {
  const discharge = batteryRate(s)
  return <><div className="stats-grid"><Stat label="Current discharge" value={discharge != null && discharge < 0 ? number(-discharge, 1, ' W') : 'Unavailable'} note={state(s)} /><Stat label="Smoothed runtime" value={s.runtime ? duration(s.runtime.smoothMinutes) : '—'} note={s.runtime ? s.runtime.samples + ' recent samples' : 'Insufficient discharge data'} /><Stat label="CPU activity" value={number(s.cpu, 0, '%')} /><Stat label="GPU engines" value={number(s.gpuEnginePct, 0, '%')} /></div>
    <Card><CardHead title="Discharge rate" subtitle="Battery class driver · last hour" icon={Zap} /><Chart points={points} metrics={['dischargeW']} unit="W" /></Card>
    <Card><CardHead title="Concurrent activity" subtitle="Additional context for battery use" icon={Activity} /><div className="detail-grid">
      <Stat label="Network receive" value={s.networkReceivedBps == null ? 'Unavailable' : bytes(s.networkReceivedBps) + '/s'} />
      <Stat label="Network send" value={s.networkSentBps == null ? 'Unavailable' : bytes(s.networkSentBps) + '/s'} />
      <Stat label="Display brightness" value={number(s.inventory.brightnessPct, 0, '%')} note={'Sampled ' + dateTime(s.inventory.brightnessSampleAt)} />
      <Stat label="Windows power plan" value={s.inventory.powerPlan ?? 'Unavailable'} /></div></Card>
    <Card><CardHead title="Interpretation" icon={TrendingDown} />{s.findings.filter(f => f.title.includes('battery') || f.title.includes('Battery')).map(f => <div className="finding" key={f.title}><h3>{f.title}</h3><p>{f.observation}</p><p>{f.explanation} {f.action}</p><small>{f.limitation}</small></div>)}
      <p className="notice"><Info size={16} /> Concurrent activity can suggest contributing factors. Per-application power is unavailable. <LinkButton onClick={() => navigate('Diagnostics')}>Diagnostics</LinkButton></p></Card></>
}
export function ActivityPage({ events, call, notify }: Pick<PageProps, 'events' | 'call' | 'notify'>) {
  return <Card><CardHead title="Alert history" subtitle="Locally recorded notifications and observations" icon={AlertTriangle} action={<button className="button" onClick={async () => { if (await call<boolean>('test_notification')) notify('Test notification requested') }}>Test notification</button>} />{events[1].length ? <div className="event-list">{events[1].map((a, i) => <div key={i}><Badge tone="amber">{a.kind}</Badge><span><strong>{a.message}</strong><small>{dateTime(a.timestamp)}</small></span></div>)}</div> : <Empty title="No alerts recorded">Alerts will appear when a configured threshold or transition is observed.</Empty>}</Card>
}
export function GapList({ events }: { events: Events }) {
  return <><Sessions events={events} /><Card><CardHead title="Sleep and resume" subtitle="Windows Power-Troubleshooter events" icon={History} />
    {events[3].length ? <div className="table-wrap"><table><thead><tr><th>Sleep</th><th>Resume</th><th>Duration</th><th>Wake source</th><th>Battery</th></tr></thead><tbody>{events[3].map((g, i) => <tr key={i}><td>{dateTime(g.start)}</td><td>{dateTime(g.end)}</td><td>{duration((g.end - g.start) / 60000)}</td><td>{g.reason}</td><td>{number(g.before, 0, '%')} → {number(g.after, 0, '%')}</td></tr>)}</tbody></table></div> : <Empty title="No supported sleep events found">Event availability varies with the Windows sleep model.</Empty>}
    <p className="notice"><Info size={16} /> Battery values use nearby recorded samples when available. Wake source categories come from Windows events.</p></Card>
    <Card><CardHead title="Monitoring gaps" subtitle="Possible sleep or application downtime" icon={History} />{events[2].length ? <div className="table-wrap"><table><thead><tr><th>Start</th><th>End</th><th>Battery change</th></tr></thead><tbody>{events[2].map((g, i) => <tr key={i}><td>{dateTime(g.start)}</td><td>{dateTime(g.end)}</td><td>{number(g.before, 0, '%')} → {number(g.after, 0, '%')}</td></tr>)}</tbody></table></div> : <Empty title="No gaps recorded" />}
    <p className="notice"><Info size={16} /> A gap alone cannot confirm sleep, shutdown or an unexpected wake.</p></Card></>
}
export function ReportsPage({ settings, save, call, notify }: PageProps) {
  return <><Card><CardHead title="Export system report" subtitle="Save a local copy using the Windows file picker" icon={Download} /><div className="button-row">
    {(['html', 'json', 'csv'] as const).map(f => <button key={f} className="button" onClick={async () => { if (await call<boolean>('export_report', { format: f })) notify('Report saved') }}><Download size={15} /> {f === 'html' ? 'Printable HTML' : f.toUpperCase()}</button>)}</div>
    <p className="notice"><ShieldCheck size={16} /> Reports stay on this device until you choose to share them.</p></Card>
    <Card><CardHead title="Export privacy" subtitle="Applied to future exports" icon={ShieldCheck} />
      <label className="check-line"><input type="checkbox" checked={settings.exportProcesses} onChange={e => void save({ ...settings, exportProcesses: e.target.checked })} /> Include process details in JSON and HTML</label>
      <label className="check-line"><input type="checkbox" checked={settings.exportMachine} onChange={e => void save({ ...settings, exportMachine: e.target.checked })} /> Include machine name</label>
      <p className="notice"><Info size={16} /> Hardware serial numbers are never collected. Device and volume names can still identify your hardware.</p></Card></>
}
