use std::time::{Duration, Instant};

use chrono::Utc;
use sysinfo::{Disks, Networks, System};

use crate::{
    config::HostSettings,
    models::{DiskStatus, LocalHostConfig, LocalHostStatus},
    state::AppState,
};

/// 本机指标采集任务（sysinfo）：CPU、内存、根分区磁盘、网络速率、负载与运行时间。
pub async fn run(state: AppState, local: LocalHostConfig, fallback: HostSettings) {
    let interval_sec = if local.monitor.interval_sec > 0 {
        local.monitor.interval_sec
    } else {
        fallback.interval_sec.max(1)
    };
    let interval = Duration::from_secs(interval_sec.max(1));

    let mut system = System::new_all();
    // CPU 使用率需要两次采样，先建立基线
    system.refresh_cpu_usage();
    tokio::time::sleep(Duration::from_millis(200)).await;

    let host_root = std::env::var("HOMEPAGE_HOST_ROOT")
        .ok()
        .map(|value| value.trim().trim_end_matches('/').to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_default();
    let mut disks = Disks::new_with_refreshed_list();
    let mut networks = Networks::new_with_refreshed_list();
    let mut last_net_at = Instant::now();
    let (mut last_rx, mut last_tx) = network_totals(&networks);

    loop {
        system.refresh_cpu_usage();
        system.refresh_memory();
        disks.refresh(true);
        networks.refresh(true);

        let (rx, tx) = network_totals(&networks);
        let elapsed = last_net_at.elapsed().as_secs_f64().max(0.001);
        let net_rx_bps = rx.saturating_sub(last_rx) as f64 / elapsed;
        let net_tx_bps = tx.saturating_sub(last_tx) as f64 / elapsed;
        last_rx = rx;
        last_tx = tx;
        last_net_at = Instant::now();

        let disk_list = disk_statuses(&disks, &host_root);
        let (disk_used, disk_total) = disk_usage(&disk_list);
        let (swap_used, swap_total) = swap_usage();
        let mem_total = system.total_memory();
        let mem_used = system.used_memory();

        let load = System::load_average();
        let status = LocalHostStatus {
            id: local.id.clone(),
            name: local.name.clone(),
            online: true,
            os: System::long_os_version().or_else(System::name),
            hostname: System::host_name(),
            kernel_version: System::kernel_version(),
            uptime_sec: System::uptime(),
            cpu_percent: round2(system.global_cpu_usage() as f64),
            mem_used_bytes: mem_used,
            mem_total_bytes: mem_total,
            mem_percent: percent(mem_used, mem_total),
            disk_used_bytes: disk_used,
            disk_total_bytes: disk_total,
            disk_percent: percent(disk_used, disk_total),
            disks: disk_list,
            cpu_temperature_c: cpu_temperature(),
            fan_rpm: fan_speed_rpm(),
            swap_used_bytes: swap_used,
            swap_total_bytes: swap_total,
            net_rx_bps: round2(net_rx_bps),
            net_tx_bps: round2(net_tx_bps),
            load_avg: Some([round2(load.one), round2(load.five), round2(load.fifteen)]),
            checked_at: Utc::now(),
        };

        state.update_local_host(status).await;
        tokio::time::sleep(interval).await;
    }
}

/// 收集宿主机可见的所有磁盘（过滤虚拟文件系统、容器 bind mount 重复项）。
fn disk_statuses(disks: &Disks, host_root: &str) -> Vec<DiskStatus> {
    let mut entries: Vec<DiskStatus> = Vec::new();
    for disk in disks.list() {
        let raw_mount = disk.mount_point().to_string_lossy();
        let mount_point = normalize_mount_point(&raw_mount, host_root);
        let file_system = disk.file_system().to_string_lossy().to_ascii_lowercase();
        let total_bytes = disk.total_space();
        if total_bytes == 0 || is_ignored_disk(&file_system, &mount_point) {
            continue;
        }
        let free_bytes = disk.available_space().min(total_bytes);
        entries.push(DiskStatus {
            name: disk.name().to_string_lossy().to_string(),
            mount_point,
            total_bytes,
            free_bytes,
        });
    }

    // 根分区优先，其余按挂载点排序，保证 Disk1 / Disk2 顺序稳定
    entries.sort_by(|a, b| {
        let rank = |disk: &DiskStatus| u8::from(disk.mount_point != "/");
        rank(a)
            .cmp(&rank(b))
            .then_with(|| a.mount_point.cmp(&b.mount_point))
    });

    // 去重：同一挂载点、同一设备或容量/空闲完全一致的条目
    // （容器内 `/` overlay 与 `/data`、`/host` bind mount 可能指向同一宿主机分区）
    let mut unique: Vec<DiskStatus> = Vec::with_capacity(entries.len());
    for entry in entries {
        let duplicated = unique.iter().any(|seen| {
            seen.mount_point == entry.mount_point
                || (!seen.name.is_empty() && seen.name == entry.name)
                || (seen.total_bytes == entry.total_bytes && seen.free_bytes == entry.free_bytes)
        });
        if !duplicated {
            unique.push(entry);
        }
    }
    unique
}

/// 容器内通过 `/host` 只读挂载宿主机根目录，展示时还原为宿主机真实挂载点。
fn normalize_mount_point(raw_mount: &str, host_root: &str) -> String {
    if host_root.is_empty() {
        return raw_mount.to_string();
    }
    if raw_mount == host_root {
        return "/".to_string();
    }
    match raw_mount.strip_prefix(host_root) {
        Some(rest) if rest.starts_with('/') => rest.to_string(),
        _ => raw_mount.to_string(),
    }
}

fn is_ignored_disk(file_system: &str, mount_point: &str) -> bool {
    // 容器内根分区通常是 overlay，需要保留；其它 overlay / 虚拟文件系统不展示。
    if mount_point == "/" && file_system.starts_with("overlay") {
        return false;
    }
    if file_system.starts_with("overlay")
        || file_system.starts_with("fuse.")
        || matches!(
            file_system,
            "squashfs"
                | "tmpfs"
                | "devtmpfs"
                | "proc"
                | "sysfs"
                | "devpts"
                | "cgroup"
                | "cgroup2"
                | "mqueue"
                | "hugetlbfs"
                | "securityfs"
                | "pstore"
                | "autofs"
                | "tracefs"
                | "debugfs"
                | "configfs"
                | "fusectl"
                | "bpf"
                | "efivarfs"
                | "nsfs"
                | "ramfs"
                | "rpc_pipefs"
                | "binfmt_misc"
                | "nfsd"
                | "binder"
                | "selinuxfs"
        )
    {
        return true;
    }
    let mount_point = mount_point.trim();
    mounted_under(mount_point, "/proc")
        || mounted_under(mount_point, "/sys")
        || mounted_under(mount_point, "/dev")
        || mounted_under(mount_point, "/run")
        || mounted_under(mount_point, "/snap")
        || mounted_under(mount_point, "/var/lib/docker")
        || mounted_under(mount_point, "/var/lib/containerd")
}

fn mounted_under(mount_point: &str, prefix: &str) -> bool {
    mount_point == prefix
        || mount_point
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn disk_usage(disks: &[DiskStatus]) -> (u64, u64) {
    let disk = disks
        .iter()
        .find(|disk| disk.mount_point == "/")
        .or_else(|| disks.first());
    match disk {
        Some(disk) => (
            disk.total_bytes.saturating_sub(disk.free_bytes),
            disk.total_bytes,
        ),
        None => (0, 0),
    }
}

fn network_totals(networks: &Networks) -> (u64, u64) {
    networks
        .list()
        .iter()
        .filter(|(name, _)| !name.as_str().starts_with("lo"))
        .fold((0_u64, 0_u64), |(rx, tx), (_, data)| {
            (
                rx.saturating_add(data.total_received()),
                tx.saturating_add(data.total_transmitted()),
            )
        })
}

/// 从 /proc/meminfo 读取 Swap 已用/总量（字节）。
fn swap_usage() -> (u64, u64) {
    let Ok(content) = std::fs::read_to_string("/proc/meminfo") else {
        return (0, 0);
    };
    let mut total_kb = 0_u64;
    let mut free_kb = 0_u64;
    for line in content.lines() {
        let mut parts = line.split_whitespace();
        match parts.next() {
            Some("SwapTotal:") => {
                total_kb = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
            }
            Some("SwapFree:") => {
                free_kb = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
            }
            _ => {}
        }
    }
    let total = total_kb.saturating_mul(1024);
    let free = free_kb.saturating_mul(1024);
    (total.saturating_sub(free), total)
}

/// 读取 CPU 温度：优先 coretemp Package / Tctl，其次其它 hwmon，最后 thermal_zone。
fn cpu_temperature() -> Option<f64> {
    let mut best: Option<(u8, f64)> = None;
    if let Ok(entries) = std::fs::read_dir("/sys/class/hwmon") {
        for entry in entries.flatten() {
            let dir = entry.path();
            let chip = std::fs::read_to_string(dir.join("name"))
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase();
            let Ok(files) = std::fs::read_dir(&dir) else {
                continue;
            };
            for file in files.flatten() {
                let file_name = file.file_name().to_string_lossy().to_string();
                if !(file_name.starts_with("temp") && file_name.ends_with("_input")) {
                    continue;
                }
                let label_path = file.path().with_file_name(file_name.replace("_input", "_label"));
                let label = std::fs::read_to_string(label_path)
                    .unwrap_or_default()
                    .trim()
                    .to_ascii_lowercase();
                let Ok(raw) = std::fs::read_to_string(file.path()) else {
                    continue;
                };
                let Ok(mut value) = raw.trim().parse::<f64>() else {
                    continue;
                };
                if !value.is_finite() || value <= 0.0 {
                    continue;
                }
                if value > 1000.0 {
                    value /= 1000.0;
                }
                if !(0.0..150.0).contains(&value) {
                    continue;
                }
                let priority = if chip == "coretemp" && label.contains("package") {
                    0
                } else if matches!(chip.as_str(), "k10temp" | "zenpower")
                    && matches!(label.as_str(), "tctl" | "tdie")
                {
                    0
                } else if chip == "coretemp" && label.starts_with("core") {
                    1
                } else if label.contains("cpu") || label.contains("package") {
                    1
                } else if chip == "nvme" || chip == "iwlwifi" {
                    10
                } else {
                    5
                };
                if best.map(|(p, _)| priority < p).unwrap_or(true) {
                    best = Some((priority, value));
                }
            }
        }
    }
    if let Some((_, value)) = best {
        return Some(round2(value));
    }

    // 兜底：/sys/class/thermal/thermal_zone*/
    let mut best_zone: Option<(u8, f64)> = None;
    if let Ok(entries) = std::fs::read_dir("/sys/class/thermal") {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.starts_with("thermal_zone") {
                continue;
            }
            let dir = entry.path();
            let zone_type = std::fs::read_to_string(dir.join("type"))
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase();
            let Ok(raw) = std::fs::read_to_string(dir.join("temp")) else {
                continue;
            };
            let Ok(mut value) = raw.trim().parse::<f64>() else {
                continue;
            };
            if value > 1000.0 {
                value /= 1000.0;
            }
            if !(0.0..150.0).contains(&value) {
                continue;
            }
            let priority = if zone_type.contains("x86_pkg_temp") || zone_type.contains("cpu") {
                0
            } else if zone_type.starts_with("pch") || zone_type.starts_with("sen") {
                5
            } else {
                8
            };
            if best_zone.map(|(p, _)| priority < p).unwrap_or(true) {
                best_zone = Some((priority, value));
            }
        }
    }
    best_zone.map(|(_, value)| round2(value))
}

/// 读取风扇转速（RPM）：取第一个可用的 hwmon fan*_input；没有则返回 None。
fn fan_speed_rpm() -> Option<u32> {
    let entries = std::fs::read_dir("/sys/class/hwmon").ok()?;
    for entry in entries.flatten() {
        let Ok(files) = std::fs::read_dir(entry.path()) else {
            continue;
        };
        let mut fans: Vec<(String, u32)> = Vec::new();
        for file in files.flatten() {
            let file_name = file.file_name().to_string_lossy().to_string();
            if !(file_name.starts_with("fan") && file_name.ends_with("_input")) {
                continue;
            }
            let Ok(raw) = std::fs::read_to_string(file.path()) else {
                continue;
            };
            if let Ok(rpm) = raw.trim().parse::<u32>() {
                fans.push((file_name, rpm));
            }
        }
        fans.sort_by(|a, b| a.0.cmp(&b.0));
        if let Some((_, rpm)) = fans.into_iter().find(|(_, rpm)| *rpm > 0) {
            return Some(rpm);
        }
    }
    None
}

fn percent(used: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        round2(used as f64 / total as f64 * 100.0)
    }
}

fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_host_root_mounts() {
        assert_eq!(normalize_mount_point("/host", "/host"), "/");
        assert_eq!(normalize_mount_point("/host/boot/efi", "/host"), "/boot/efi");
        assert_eq!(normalize_mount_point("/boot/efi", "/host"), "/boot/efi");
        assert_eq!(normalize_mount_point("/boot/efi", ""), "/boot/efi");
    }

    #[test]
    fn ignores_virtual_and_duplicate_mounts() {
        assert!(!is_ignored_disk("overlay", "/"));
        assert!(!is_ignored_disk("ext4", "/boot/efi"));
        assert!(is_ignored_disk("overlay", "/var/lib/docker/rootfs"));
        assert!(is_ignored_disk("tmpfs", "/run"));
        assert!(is_ignored_disk("ext4", "/proc"));
        assert!(is_ignored_disk("ext4", "/snap/core"));
    }

    #[test]
    fn prefers_root_disk_for_summary() {
        let disks = vec![
            DiskStatus {
                name: "/dev/sdb1".to_string(),
                mount_point: "/data".to_string(),
                total_bytes: 100,
                free_bytes: 40,
            },
            DiskStatus {
                name: "/dev/sda1".to_string(),
                mount_point: "/".to_string(),
                total_bytes: 200,
                free_bytes: 50,
            },
        ];
        assert_eq!(disk_usage(&disks), (150, 200));
        assert_eq!(
            disk_usage(&[DiskStatus {
                name: "/dev/sdb1".to_string(),
                mount_point: "/data".to_string(),
                total_bytes: 100,
                free_bytes: 40,
            }]),
            (60, 100)
        );
    }
}
