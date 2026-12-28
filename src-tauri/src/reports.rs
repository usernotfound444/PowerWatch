use crate::{
    db::{self, Store},
    model::*,
};
use serde_json::{json, Value};

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
fn date(ms: i64) -> String {
    time::OffsetDateTime::from_unix_timestamp(ms / 1000)
        .map(|t| {
            format!(
                "{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC",
                t.year(),
                u8::from(t.month()),
                t.day(),
                t.hour(),
                t.minute(),
                t.second()
            )
        })
        .unwrap_or_else(|_| "Unknown time".into())
}
pub fn redacted(s: &Snapshot, cfg: &Settings) -> Value {
    let mut snapshot = s.clone();
    if !cfg.export_processes {
        snapshot.processes.clear();
    }
    for gpu in snapshot
        .gpus
        .iter_mut()
        .chain(snapshot.inventory.gpus.iter_mut())
    {
        gpu.adapter_luid = None;
    }
    json!({"generated":date(db::now()),"version":"1.0.0","machine":if cfg.export_machine {sysinfo::System::host_name()} else {None},
        "snapshot":snapshot,"limitations":["Firmware battery values can vary.","GPU engine utilization is the busiest observed engine.","Missing values are unavailable."]})
}
pub fn render(format: &str, s: &Snapshot, cfg: &Settings, store: &Store) -> Result<String, String> {
    let history = store.history(
        (db::now() - i64::from(cfg.retention_days) * 86_400_000).max(0),
        db::now(),
    )?;
    match format {
        "json" => {
            let mut data = redacted(s, cfg);
            data["history"] = json!(history);
            data["chargingSessions"] = json!(store.sessions()?);
            data["alerts"] = json!(store.alerts()?);
            data["monitoringGaps"] = json!(store.gaps()?);
            data["sleepEvents"] = json!(store.sleep_events()?);
            serde_json::to_string_pretty(&data).map_err(|e| e.to_string())
        }
        "csv" => {
            let mut out=String::from("timestamp_utc,cpu_percent,memory_percent,battery_percent,gpu_engine_percent,temperature_c,discharge_w,charge_w,full_mwh,design_mwh\n");
            let val = |v: Option<f64>| {
                v.filter(|v| v.is_finite())
                    .map(|v| format!("{v:.3}"))
                    .unwrap_or_default()
            };
            for p in history {
                out.push_str(&format!(
                    "{},{},{},{},{},{},{},{},{},{}\n",
                    date(p.timestamp),
                    val(p.cpu),
                    val(p.memory),
                    val(p.battery),
                    val(p.gpu),
                    val(p.temperature),
                    val(p.discharge_w),
                    val(p.charge_w),
                    val(p.full_mwh),
                    val(p.design_mwh)
                ));
            }
            Ok(out)
        }
        "html" => {
            let mut out=format!("<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><title>PowerWatch report</title><style>body{{font:15px system-ui;max-width:900px;margin:40px auto;color:#172a32}}h1,h2{{color:#126957}}table{{border-collapse:collapse;width:100%}}td,th{{padding:8px;border-bottom:1px solid #ccc;text-align:left}}@media print{{body{{margin:12mm}}}}</style><h1>PowerWatch system report</h1><p>{}</p><h2>Hardware</h2><p>{} · {} logical processors<br>{}<br>Memory {:.1} GiB</p>",
                date(s.timestamp),esc(&s.inventory.cpu),s.inventory.logical_cores,esc(&s.inventory.os),s.memory_total as f64/1073741824.0);
            for g in &s.gpus {
                out.push_str(&format!("<p>Graphics · {}</p>", esc(&g.name)));
            }
            out.push_str("<h2>Battery</h2>");
            if s.batteries.is_empty() {
                out.push_str("<p>Battery class information unavailable.</p>");
            }
            for b in &s.batteries {
                let fmt = |v: Option<f64>| {
                    v.map(|v| format!("{v:.1}"))
                        .unwrap_or_else(|| "Unavailable".into())
                };
                out.push_str(&format!(
                    "<p>{} · Reported health {}% · Design {} mWh · Full {} mWh · Rate {} W</p>",
                    esc(&b.name),
                    fmt(b.health_pct),
                    fmt(b.design_mwh),
                    fmt(b.full_mwh),
                    fmt(b.rate_w)
                ));
            }
            out.push_str(&format!(
                "<h2>Resources</h2><p>CPU {:.1}% · Memory {:.1} GiB used</p>",
                s.cpu,
                s.memory_used as f64 / 1073741824.0
            ));
            out.push_str("<h2>Power and temperatures</h2>");
            out.push_str(&format!(
                "<p>Windows power plan · {}</p>",
                esc(s.inventory.power_plan.as_deref().unwrap_or("Unavailable"))
            ));
            for g in &s.gpus {
                let power = g
                    .power_w
                    .map(|v| format!("{v:.1} W"))
                    .unwrap_or_else(|| "Unavailable".into());
                let temp = g
                    .temperature_c
                    .map(|v| format!("{v:.1} °C"))
                    .unwrap_or_else(|| "Unavailable".into());
                out.push_str(&format!(
                    "<p>{} · GPU power {} · Temperature {}</p>",
                    esc(&g.name),
                    power,
                    temp
                ));
            }
            out.push_str("<h2>Storage</h2>");
            for d in &s.drives {
                out.push_str(&format!(
                    "<p>{} · {} · {:.1} GiB capacity · Health {}</p>",
                    esc(&d.name),
                    esc(&d.mount),
                    d.total as f64 / 1073741824.0,
                    esc(d.health.as_deref().unwrap_or("Unavailable"))
                ));
            }
            out.push_str("<h2>Charging sessions</h2>");
            for session in store.sessions()?.into_iter().take(50) {
                out.push_str(&format!(
                    "<p>{} to {} · {}</p>",
                    date(session.start),
                    session.end.map(date).unwrap_or_else(|| "Ongoing".into()),
                    if session.complete {
                        "Completed"
                    } else {
                        "Partial"
                    }
                ));
            }
            out.push_str("<h2>Findings</h2>");
            for f in &s.findings {
                out.push_str(&format!(
                    "<h3>{}</h3><p>{}<br>Source: {}<br>{}<br>Suggested action: {}<br>Limit: {}</p>",
                    esc(&f.title),
                    esc(&f.observation),
                    esc(&f.source),
                    esc(&f.explanation),
                    esc(&f.action),
                    esc(&f.limitation)
                ));
            }
            if cfg.export_processes {
                out.push_str("<h2>Processes</h2><table><tr><th>Name</th><th>PID</th><th>CPU</th><th>Memory</th></tr>");
                for p in &s.processes {
                    out.push_str(&format!(
                        "<tr><td>{}</td><td>{}</td><td>{:.1}%</td><td>{:.0} MiB</td></tr>",
                        esc(&p.name),
                        p.pid,
                        p.cpu,
                        p.memory as f64 / 1048576.0
                    ));
                }
                out.push_str("</table>");
            }
            if cfg.export_machine {
                if let Some(name) = sysinfo::System::host_name() {
                    out.push_str(&format!("<p>Machine: {}</p>", esc(&name)));
                }
            }
            out.push_str("<h2>Recent alerts</h2>");
            for a in store.alerts()?.into_iter().take(50) {
                out.push_str(&format!(
                    "<p>{} · {} · {}</p>",
                    date(a.timestamp),
                    esc(&a.kind),
                    esc(&a.message)
                ));
            }
            out.push_str("<h2>Observed history</h2><table><tr><th>Time</th><th>CPU</th><th>Battery</th><th>Discharge W</th></tr>");
            for p in history.into_iter().rev().take(100) {
                let fmt =
                    |v: Option<f64>| v.map(|v| format!("{v:.1}")).unwrap_or_else(|| "—".into());
                out.push_str(&format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    date(p.timestamp),
                    fmt(p.cpu),
                    fmt(p.battery),
                    fmt(p.discharge_w)
                ));
            }
            out.push_str("</table><p>Firmware readings and estimates have limitations. Missing values are unavailable. This report cannot establish physical hardware condition.</p></html>");
            Ok(out)
        }
        _ => Err("Unsupported report format".into()),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn privacy_and_escaping() {
        let mut s = Snapshot::default();
        s.processes.push(Process {
            name: "private.exe".into(),
            ..Default::default()
        });
        let value = redacted(&s, &Settings::default()).to_string();
        assert!(!value.contains("private.exe"));
        assert_eq!(esc("<a>&\""), "&lt;a&gt;&amp;&quot;");
    }
}
