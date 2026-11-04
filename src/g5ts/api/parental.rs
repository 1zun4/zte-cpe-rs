//! Parental control: per-device internet access time rules.

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::g5ts::G5tsClient;
use crate::g5ts::commands::{
    RouterDeletePctrlByMacCommand, RouterGetMacsSettedPctrlCommand, RouterGetPctrlByMacCommand,
    RouterSetPctrlCommand,
};
use crate::g5ts::serde_util::{lenient_vec, opt_bool, opt_string};

/// Day names in the order the router uses.
pub const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct PctrlRule {
    /// UCI section name, used to change or delete the rule.
    #[serde(default)]
    pub section: String,
    /// Space separated day names, e.g. `"Mon Tue"`.
    #[serde(default, deserialize_with = "opt_string")]
    pub weekdays: Option<String>,
    /// `HH:MM`
    #[serde(default, deserialize_with = "opt_string")]
    pub start_time: Option<String>,
    /// `HH:MM`
    #[serde(default, deserialize_with = "opt_string")]
    pub stop_time: Option<String>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub enabled: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct PctrlSchedule {
    /// Day names from [`WEEKDAYS`].
    pub weekdays: Vec<String>,
    /// `HH:MM`
    pub start: String,
    /// `HH:MM`
    pub stop: String,
    pub enabled: bool,
}

#[derive(Deserialize, Debug, Clone, Default)]
struct PctrlMacs {
    #[serde(default, deserialize_with = "lenient_vec")]
    macs: Vec<String>,
}

/// Normalize day names (any case, any order) to the router's order.
pub fn normalize_weekdays(days: &[String]) -> Result<String> {
    let mut picked = [false; 7];
    for d in days {
        match WEEKDAYS
            .iter()
            .position(|w| w.eq_ignore_ascii_case(d.trim()))
        {
            Some(i) => picked[i] = true,
            None => bail!(
                "unknown weekday {d:?}, expected one of {}",
                WEEKDAYS.join(", ")
            ),
        }
    }
    if !picked.contains(&true) {
        bail!("no weekday given");
    }
    Ok(WEEKDAYS
        .iter()
        .zip(picked)
        .filter(|(_, p)| *p)
        .map(|(d, _)| *d)
        .collect::<Vec<_>>()
        .join(" "))
}

fn hhmm(time: &str) -> Result<String> {
    let parsed = time
        .split_once(':')
        .and_then(|(h, m)| Some((h.trim().parse::<u32>().ok()?, m.trim().parse::<u32>().ok()?)));
    match parsed {
        Some((h, m)) if h < 24 && m < 60 => Ok(format!("{h:02}:{m:02}")),
        _ => bail!("invalid time {time:?}, expected HH:MM"),
    }
}

fn parse_rules(data: Value) -> Result<Vec<PctrlRule>> {
    let Value::Object(map) = data else {
        return Ok(Vec::new());
    };
    let mut rules = map
        .into_iter()
        .filter(|(_, v)| v.is_object())
        .map(|(section, v)| {
            let mut r: PctrlRule = serde_json::from_value(v)
                .with_context(|| format!("Failed to parse parental control rule {section}"))?;
            r.section = section;
            Ok(r)
        })
        .collect::<Result<Vec<_>>>()?;
    rules.sort_by(|a, b| a.section.cmp(&b.section));
    Ok(rules)
}

impl G5tsClient {
    pub async fn parental_rules(&self, mac: &str) -> Result<Vec<PctrlRule>> {
        let data = self
            .send(&RouterGetPctrlByMacCommand {
                src_mac: mac.to_string(),
            })
            .await
            .context("Failed to get parental control rules")?;
        parse_rules(data)
    }

    /// MAC addresses that have access time rules.
    pub async fn parental_macs(&self) -> Result<Vec<String>> {
        let m: PctrlMacs = self
            .call(&RouterGetMacsSettedPctrlCommand::default())
            .await
            .context("Failed to get devices with parental control")?;
        Ok(m.macs)
    }

    pub async fn parental_add_rule(&self, mac: &str, s: &PctrlSchedule) -> Result<()> {
        self.send(&RouterSetPctrlCommand::Add {
            src_mac: mac.to_string(),
            weekdays: normalize_weekdays(&s.weekdays)?,
            start_time: hhmm(&s.start)?,
            stop_time: hhmm(&s.stop)?,
            enabled: s.enabled,
        })
        .await
        .context("Failed to add parental control rule")?;
        Ok(())
    }

    pub async fn parental_modify_rule(
        &self,
        mac: &str,
        section: &str,
        s: &PctrlSchedule,
    ) -> Result<()> {
        self.send(&RouterSetPctrlCommand::Modify {
            src_mac: mac.to_string(),
            weekdays: normalize_weekdays(&s.weekdays)?,
            start_time: hhmm(&s.start)?,
            stop_time: hhmm(&s.stop)?,
            enabled: s.enabled,
            section_id: vec![section.to_string()],
        })
        .await
        .context("Failed to change parental control rule")?;
        Ok(())
    }

    pub async fn parental_delete_rule(&self, section: &str) -> Result<()> {
        self.send(&RouterSetPctrlCommand::Delete {
            section_id: vec![section.to_string()],
        })
        .await
        .context("Failed to delete parental control rule")?;
        Ok(())
    }

    pub async fn parental_clear(&self, mac: &str) -> Result<()> {
        self.send(&RouterDeletePctrlByMacCommand {
            src_mac: mac.to_string(),
        })
        .await
        .context("Failed to delete parental control rules")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn weekdays() {
        let d = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            normalize_weekdays(&d(&["sat", "Mon", "SUN"])).unwrap(),
            "Sun Mon Sat"
        );
        assert!(normalize_weekdays(&d(&["Monday"])).is_err());
        assert!(normalize_weekdays(&[]).is_err());
    }

    #[test]
    fn times() {
        assert_eq!(hhmm("8:5").unwrap(), "08:05");
        assert_eq!(hhmm("23:59").unwrap(), "23:59");
        assert!(hhmm("24:00").is_err());
        assert!(hhmm("x").is_err());
    }

    #[test]
    fn rules() {
        let r = parse_rules(json!({
            "cfg2": {"weekdays": "Sat Sun", "start_time": "10:00", "stop_time": "12:00", "enabled": "0"},
            "cfg1": {"weekdays": "Mon Tue", "start_time": "08:00", "stop_time": "20:30", "enabled": 1}
        }))
        .unwrap();
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].section, "cfg1");
        assert_eq!(r[0].enabled, Some(true));
        assert_eq!(r[1].weekdays.as_deref(), Some("Sat Sun"));
        assert!(parse_rules(json!({})).unwrap().is_empty());

        let m: PctrlMacs = serde_json::from_value(json!({"macs": []})).unwrap();
        assert!(m.macs.is_empty());
    }
}
