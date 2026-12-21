//! Temperatures and network speed: Glances is read every few seconds and the
//! last hour stays in memory, so a chart is full as soon as the page opens.

use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

pub const INTERVAL: Duration = Duration::from_secs(5);
/// One hour.
const SAMPLES: usize = 720;

/// The name of a series: `temperature:Tctl`, `received:enp2s0`, `sent:enp2s0`.
pub type Values = BTreeMap<String, f64>;

#[derive(Debug, Clone, Serialize)]
pub struct Sample {
    /// Milliseconds since 1970, as JavaScript counts them.
    pub time: u64,
    pub values: Values,
}

/// Series of the same length, one value for each time.
#[derive(Debug, Default, Serialize)]
pub struct History {
    times: VecDeque<u64>,
    series: BTreeMap<String, VecDeque<Option<f64>>>,
}

impl History {
    /// `temperature:Tctl`, `received:enp2s0`...: what Glances gave in the last hour.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.series.keys().map(String::as_str)
    }

    pub fn add(&mut self, sample: &Sample) {
        if self.times.len() == SAMPLES {
            self.times.pop_front();
            for series in self.series.values_mut() {
                series.pop_front();
            }
        }
        for name in sample.values.keys() {
            if !self.series.contains_key(name) {
                let gap = self.times.iter().map(|_| None).collect();
                self.series.insert(name.clone(), gap);
            }
        }
        self.times.push_back(sample.time);
        for (name, series) in &mut self.series {
            series.push_back(sample.values.get(name).copied());
        }
        self.series
            .retain(|_, series| series.iter().any(Option::is_some));
    }
}

/// Glances 5 wraps every list in `data`.
#[derive(Deserialize)]
struct Wrapped<T> {
    data: Vec<T>,
}

#[derive(Deserialize)]
struct Sensor {
    label: String,
    unit: String,
    value: Option<f64>,
}

#[derive(Deserialize)]
struct Interface {
    interface_name: String,
    bytes_recv_cumul: Option<f64>,
    bytes_sent_cumul: Option<f64>,
}

#[derive(Deserialize)]
struct System {
    hostname: String,
}

pub struct Glances {
    http: reqwest::Client,
    address: String,
    /// The totals of the reading before, from which the speed is worked out.
    totals: Option<(Instant, Values)>,
}

impl Glances {
    pub fn new(http: reqwest::Client, address: &str) -> Self {
        Glances {
            http,
            address: address.trim_end_matches('/').to_string(),
            totals: None,
        }
    }

    async fn get<T: serde::de::DeserializeOwned>(&self, plugin: &str) -> reqwest::Result<T> {
        let url = format!("{}/api/5/{plugin}", self.address);
        let answer = self.http.get(url).send().await?.error_for_status()?;
        answer.json().await
    }

    async fn list<T: serde::de::DeserializeOwned>(&self, plugin: &str) -> reqwest::Result<Vec<T>> {
        Ok(self.get::<Wrapped<T>>(plugin).await?.data)
    }

    /// The name of the computer Glances runs on.
    pub async fn hostname(&self) -> reqwest::Result<String> {
        Ok(self.get::<System>("system").await?.hostname)
    }

    pub async fn read(&mut self) -> reqwest::Result<Sample> {
        let (sensors, interfaces) =
            tokio::try_join!(self.list::<Sensor>("sensors"), self.list("network"))?;
        let now = Instant::now();
        let mut values = temperatures(sensors);
        let totals = network_totals(interfaces);
        if let Some((before, old)) = &self.totals {
            values.extend(speeds(old, &totals, now - *before));
        }
        self.totals = Some((now, totals));
        let time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        Ok(Sample {
            time: time.as_millis() as u64,
            values,
        })
    }
}

fn temperatures(sensors: Vec<Sensor>) -> Values {
    sensors
        .into_iter()
        .filter(|sensor| sensor.unit == "C")
        .filter_map(|sensor| Some((format!("temperature:{}", sensor.label), sensor.value?)))
        .collect()
}

fn network_totals(interfaces: Vec<Interface>) -> Values {
    let mut totals = Values::new();
    for interface in interfaces {
        let name = interface.interface_name;
        // Docker makes one of these for each container and network.
        if ["veth", "br-", "docker"]
            .iter()
            .any(|prefix| name.starts_with(prefix))
            || name == "lo"
        {
            continue;
        }
        if let (Some(received), Some(sent)) =
            (interface.bytes_recv_cumul, interface.bytes_sent_cumul)
        {
            totals.insert(format!("received:{name}"), received);
            totals.insert(format!("sent:{name}"), sent);
        }
    }
    totals
}

/// Bytes per second. A total that went down means the computer restarted.
fn speeds(old: &Values, new: &Values, elapsed: Duration) -> Values {
    let seconds = elapsed.as_secs_f64();
    new.iter()
        .filter_map(|(name, total)| {
            let difference = total - old.get(name)?;
            (difference >= 0.0 && seconds > 0.0)
                .then(|| (name.clone(), (difference / seconds).round()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(time: u64, values: &[(&str, f64)]) -> Sample {
        let values = values.iter().map(|(k, v)| (k.to_string(), *v)).collect();
        Sample { time, values }
    }

    #[test]
    fn every_series_keeps_one_value_for_each_time() {
        let mut history = History::default();
        history.add(&sample(1, &[("a", 1.0)]));
        history.add(&sample(2, &[("b", 2.0)]));
        assert_eq!(history.times, [1, 2]);
        assert_eq!(history.series["a"], [Some(1.0), None]);
        assert_eq!(history.series["b"], [None, Some(2.0)]);
    }

    #[test]
    fn after_an_hour_the_oldest_leave_and_so_does_a_sensor_that_is_gone() {
        let mut history = History::default();
        history.add(&sample(0, &[("gone", 1.0), ("a", 0.0)]));
        for time in 1..=SAMPLES as u64 {
            history.add(&sample(time, &[("a", time as f64)]));
        }
        assert_eq!(history.times.len(), SAMPLES);
        assert_eq!(history.times[0], 1);
        assert_eq!(history.series["a"][0], Some(1.0));
        assert!(!history.series.contains_key("gone"));
    }

    #[test]
    fn speed_comes_from_the_totals_and_skips_a_restart() {
        let old = sample(0, &[("sent:e", 100.0), ("received:e", 900.0)]).values;
        let new = sample(
            0,
            &[("sent:e", 1100.0), ("received:e", 5.0), ("sent:n", 9.0)],
        )
        .values;
        let speeds = speeds(&old, &new, Duration::from_secs(5));
        assert_eq!(speeds, sample(0, &[("sent:e", 200.0)]).values);
    }

    #[test]
    fn reads_what_glances_5_answers() {
        let sensors = r#"{"data":[{"label":"Tctl","unit":"C","value":50},{"label":"Fan","unit":"R","value":900},{"label":"Off","unit":"C","value":null}]}"#;
        let sensors: Wrapped<Sensor> = serde_json::from_str(sensors).expect("sensors");
        assert_eq!(
            temperatures(sensors.data),
            sample(0, &[("temperature:Tctl", 50.0)]).values
        );
        let network = r#"{"data":[{"interface_name":"enp2s0","bytes_recv_cumul":7,"bytes_sent_cumul":8},{"interface_name":"veth1","bytes_recv_cumul":1,"bytes_sent_cumul":1},{"interface_name":"lo","bytes_recv_cumul":1,"bytes_sent_cumul":1}]}"#;
        let network: Wrapped<Interface> = serde_json::from_str(network).expect("network");
        assert_eq!(
            network_totals(network.data),
            sample(0, &[("received:enp2s0", 7.0), ("sent:enp2s0", 8.0)]).values
        );
    }
}
