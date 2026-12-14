use std::time::{Duration, Instant};

use chrono::{DateTime, Timelike, Utc};
use serde::Deserialize;
use tracing::{error, info, warn};

use crate::{
    config::{WeatherLocation, WeatherSettings},
    models::WeatherSnapshot,
    state::AppState,
};

const OPEN_METEO_URL: &str = "https://api.open-meteo.com/v1/forecast";

/// 天气失败后的重试间隔：每 15 分钟一次。
pub const RETRY_INTERVAL: Duration = Duration::from_secs(15 * 60);
/// 连续失败 23 小时后停止采集，等待人工维护（重启或配置重载）。
pub const MAX_FAILURE_WINDOW: Duration = Duration::from_secs(23 * 60 * 60);

/// 后台天气采集任务：
/// - 每天本地时间 0 点后抓取一次成功数据，之后依靠前端计时器驱动 DOM 更新；
/// - 如果抓取失败，每 15 分钟重试一次，直到成功一次；
/// - 连续失败 23 小时则记录错误并停止一切抓取，等待维护。
pub async fn run(state: AppState, _settings: WeatherSettings, location: WeatherLocation) {
    let mut failure_started_at: Option<Instant> = None;

    loop {
        match fetch_weather(&state.http, &location).await {
            Ok(snapshot) => {
                failure_started_at = None;
                let offset_seconds = snapshot.utc_offset_seconds;
                info!(
                    city = %snapshot.city,
                    condition = %snapshot.condition,
                    "weather updated"
                );
                state.update_weather(snapshot).await;

                let delay = delay_until_next_local_midnight(Utc::now(), offset_seconds);
                info!(
                    seconds = delay.as_secs(),
                    "next weather fetch scheduled after local midnight"
                );
                tokio::time::sleep(delay).await;
            }
            Err(err) => {
                let started = *failure_started_at.get_or_insert_with(Instant::now);
                let elapsed = started.elapsed();
                if elapsed >= MAX_FAILURE_WINDOW {
                    error!(
                        error = %err,
                        "weather fetch failed continuously for 23 hours, stopping until maintenance"
                    );
                    return;
                }

                let remaining = MAX_FAILURE_WINDOW.saturating_sub(elapsed);
                if remaining <= RETRY_INTERVAL {
                    tokio::time::sleep(remaining).await;
                    error!(
                        error = %err,
                        "weather fetch failed continuously for 23 hours, stopping until maintenance"
                    );
                    return;
                }

                warn!(
                    error = %err,
                    retry_in_sec = RETRY_INTERVAL.as_secs(),
                    "weather fetch failed, keeping last successful data"
                );
                tokio::time::sleep(RETRY_INTERVAL).await;
            }
        }
    }
}

/// 计算给定时刻之后的下一个本地零点对应的 UTC 时间。
pub fn next_local_midnight_after(now: DateTime<Utc>, offset_seconds: i64) -> DateTime<Utc> {
    let local = now + chrono::Duration::seconds(offset_seconds);
    let tomorrow = local.date_naive().succ_opt().unwrap_or_else(|| local.date_naive());
    let local_midnight = tomorrow
        .and_hms_opt(0, 0, 0)
        .unwrap_or_else(|| local.date_naive().and_hms_opt(0, 0, 0).unwrap());
    let utc_naive = local_midnight - chrono::Duration::seconds(offset_seconds);
    DateTime::<Utc>::from_naive_utc_and_offset(utc_naive, Utc)
}

pub fn delay_until_next_local_midnight(now: DateTime<Utc>, offset_seconds: i64) -> Duration {
    let next = next_local_midnight_after(now, offset_seconds);
    (next - now).to_std().unwrap_or(Duration::ZERO)
}

#[derive(Debug, Deserialize)]
struct ForecastResponse {
    #[serde(default)]
    utc_offset_seconds: Option<i64>,
    #[serde(default)]
    current: Option<CurrentWeather>,
    #[serde(default)]
    hourly: Option<HourlyWeather>,
}

#[derive(Debug, Deserialize)]
struct CurrentWeather {
    #[serde(default)]
    time: Option<String>,
    #[serde(default)]
    temperature_2m: Option<f64>,
    #[serde(default)]
    apparent_temperature: Option<f64>,
    #[serde(default)]
    weather_code: Option<u32>,
}

#[derive(Debug, Deserialize)]
struct HourlyWeather {
    #[serde(default)]
    time: Vec<String>,
    #[serde(default)]
    temperature_2m: Vec<Option<f64>>,
}

/// 当天逐小时温度压缩后的 13 个采样点：今天 0 点起每 2 小时一个，另加明天 0 点。
#[derive(Debug)]
pub struct WeatherChart {
    /// 13 根柱子的相对高度（14–46），第 13 根为明天 0 点
    pub bars: Vec<f64>,
    /// 每根柱子对应的本地时间（HH:MM）
    pub bar_times: Vec<String>,
    /// 每根柱子对应的实际温度
    pub bar_temperatures: Vec<f64>,
    pub highlight_index: usize,
    pub peak_c: f64,
}

pub async fn fetch_weather(
    client: &reqwest::Client,
    location: &WeatherLocation,
) -> Result<WeatherSnapshot, String> {
    let response = client
        .get(OPEN_METEO_URL)
        .query(&[
            ("latitude", location.latitude.to_string()),
            ("longitude", location.longitude.to_string()),
            (
                "current",
                "temperature_2m,apparent_temperature,weather_code".to_string(),
            ),
            ("hourly", "temperature_2m".to_string()),
            ("timezone", location.timezone.clone()),
            ("forecast_days", "2".to_string()),
        ])
        .timeout(Duration::from_secs(8))
        .send()
        .await
        .map_err(|e| format!("request failed: {e}"))?;

    if !response.status().is_success() {
        return Err(format!(
            "open-meteo returned HTTP {}",
            response.status().as_u16()
        ));
    }

    let data: ForecastResponse = response
        .json()
        .await
        .map_err(|e| format!("invalid open-meteo JSON: {e}"))?;

    let (hourly_times, hourly_temps) = data
        .hourly
        .map(|h| (h.time, h.temperature_2m))
        .unwrap_or_default();
    let chart = build_chart(&hourly_times, &hourly_temps)?;
    let current = data.current.as_ref();
    let utc_offset_seconds = data.utc_offset_seconds.unwrap_or(0);
    let local_hour = current
        .and_then(|c| c.time.as_deref())
        .and_then(hour_from_local_time)
        .or_else(|| Some((Utc::now() + chrono::Duration::seconds(utc_offset_seconds)).hour()))
        .unwrap_or_else(|| Utc::now().hour());

    let condition = current
        .and_then(|c| c.weather_code)
        .map(weather_code_text)
        .unwrap_or("Unknown");
    let temperature_c = current.and_then(|c| c.temperature_2m);
    let feels_like_c = current
        .and_then(|c| c.apparent_temperature)
        .or(temperature_c)
        .or_else(|| chart.bar_temperatures.iter().copied().reduce(f64::max))
        .unwrap_or(0.0);

    let current_index = current_bar_index(local_hour, chart.bars.len());

    Ok(WeatherSnapshot {
        city: location.city.clone(),
        condition: condition.to_string(),
        temperature_c,
        feels_like_c,
        peak_c: chart.peak_c,
        bars: chart.bars,
        bar_times: chart.bar_times,
        bar_temperatures: chart.bar_temperatures,
        highlight_index: chart.highlight_index,
        current_index,
        utc_offset_seconds,
        updated_at: Utc::now(),
        source: "open-meteo".to_string(),
    })
}

/// 将逐小时数据压缩为 13 个采样点（今天 0 点、2 点……22 点、明天 0 点），
/// 计算柱子相对高度、对应时间、实际温度、峰值下标与峰值温度。
pub fn build_chart(times: &[String], temps: &[Option<f64>]) -> Result<WeatherChart, String> {
    let mut pairs: Vec<(String, f64)> = times
        .iter()
        .cloned()
        .zip(temps.iter().copied())
        .filter_map(|(time, temp)| {
            let value = temp?;
            if !value.is_finite() || time.is_empty() {
                return None;
            }
            Some((time, value))
        })
        .collect();
    if pairs.len() < 2 {
        return Err("hourly temperature data is empty".to_string());
    }

    // 今天 0 点起每 2 小时取一个点，共 12 个当天采样点，第 13 个取明天 0 点
    pairs = pairs.into_iter().step_by(2).take(13).collect();
    while pairs.len() < 13 {
        let last = pairs.last().cloned().unwrap_or_else(|| (String::new(), 0.0));
        pairs.push(last);
    }

    let temperatures: Vec<f64> = pairs.iter().map(|(_, temp)| *temp).collect();
    let min = temperatures.iter().copied().fold(f64::INFINITY, f64::min);
    let max = temperatures.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let highlight_index = temperatures
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map(|(i, _)| i)
        .unwrap_or(0);
    let span = max - min;

    let bars = temperatures
        .iter()
        .map(|v| {
            let ratio = if span <= f64::EPSILON {
                0.5
            } else {
                (v - min) / span
            };
            round1(14.0 + ratio * 32.0)
        })
        .collect();

    let first_date = pairs
        .first()
        .and_then(|(time, _)| time.split_once('T').map(|(date, _)| date.to_string()));
    let bar_times = pairs
        .iter()
        .enumerate()
        .map(|(index, (time, _))| {
            let day_changed = first_date
                .as_deref()
                .zip(time.split_once('T').map(|(date, _)| date))
                .map(|(first, date)| first != date)
                .unwrap_or(false);
            if index == 12 && day_changed {
                "24:00".to_string()
            } else {
                hour_label(time)
            }
        })
        .collect();

    Ok(WeatherChart {
        bars,
        bar_times,
        bar_temperatures: temperatures.iter().map(|temp| round1(*temp)).collect(),
        highlight_index,
        peak_c: round1(max),
    })
}

fn hour_label(time: &str) -> String {
    time.rsplit_once('T')
        .map(|(_, clock)| clock.chars().take(5).collect())
        .unwrap_or_else(|| time.to_string())
}

fn hour_from_local_time(time: &str) -> Option<u32> {
    time.rsplit_once('T')?
        .1
        .get(0..2)?
        .parse::<u32>()
        .ok()
        .filter(|hour| *hour < 24)
}

/// 当前时间所在的 2 小时时段对应的柱子下标（0 点 → 0，22 点 → 11）。
/// 第 13 根是明天 0 点，永不参与当前高亮。
pub fn current_bar_index(hour: u32, bar_count: usize) -> usize {
    if bar_count <= 1 {
        return 0;
    }
    let active_count = bar_count - 1;
    ((hour / 2) as usize).min(active_count - 1)
}

pub fn weather_code_text(code: u32) -> &'static str {
    match code {
        0 => "Clear",
        1 => "Mainly Clear",
        2 => "Partly Cloudy",
        3 => "Overcast",
        45 | 48 => "Fog",
        51 | 53 | 55 | 56 | 57 => "Drizzle",
        61 | 63 | 65 | 66 | 67 => "Rain",
        71 | 73 | 75 | 77 => "Snow",
        80..=82 => "Rain Showers",
        85 | 86 => "Snow Showers",
        95 | 96 | 99 => "Thunderstorm",
        _ => "Unknown",
    }
}

fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chart_samples_hours_and_finds_peak() {
        let times: Vec<String> = (0..48)
            .map(|i| {
                if i < 24 {
                    format!("2026-12-15T{i:02}:00")
                } else {
                    format!("2026-12-16T{:02}:00", i - 24)
                }
            })
            .collect();
        let temps: Vec<Option<f64>> = (0..48)
            .map(|i| Some(20.0 + (i as f64 * 0.5)))
            .collect();
        let chart = build_chart(&times, &temps).unwrap();
        assert_eq!(chart.bars.len(), 13);
        assert_eq!(chart.bar_times.len(), 13);
        assert_eq!(chart.bar_temperatures.len(), 13);
        assert_eq!(chart.bar_times[0], "00:00");
        assert_eq!(chart.bar_times[11], "22:00");
        assert_eq!(chart.bar_times[12], "24:00");
        assert_eq!(chart.highlight_index, 12);
        assert_eq!(chart.peak_c, 32.0);
        assert_eq!(chart.bars[12], 46.0);
        assert_eq!(chart.bars[0], 14.0);
        assert_eq!(chart.bar_temperatures[12], 32.0);
    }

    #[test]
    fn next_midnight_is_local_zero_hour() {
        let now = DateTime::parse_from_rfc3339("2026-12-15T16:30:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let next = next_local_midnight_after(now, 8 * 3600);
        assert_eq!(next.to_rfc3339(), "2026-12-16T16:00:00+00:00");
        assert_eq!(delay_until_next_local_midnight(now, 8 * 3600).as_secs(), 23 * 3600 + 30 * 60);
    }

    #[test]
    fn current_bar_tracks_two_hour_slots() {
        assert_eq!(current_bar_index(0, 13), 0);
        assert_eq!(current_bar_index(1, 13), 0);
        assert_eq!(current_bar_index(6, 13), 3);
        assert_eq!(current_bar_index(14, 13), 7);
        assert_eq!(current_bar_index(23, 13), 11);
    }

    #[test]
    fn empty_hourly_is_error() {
        assert!(build_chart(&[], &[]).is_err());
    }
}
