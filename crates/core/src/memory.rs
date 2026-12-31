use crate::manifest::ManifestMemory;

pub const MIN_MAX_MB: u32 = 1024;
pub const RESERVE_MB: u32 = 2048;

#[cfg(windows)]
pub fn system_memory_mb() -> Option<u32> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut status = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        dwMemoryLoad: 0,
        ullTotalPhys: 0,
        ullAvailPhys: 0,
        ullTotalPageFile: 0,
        ullAvailPageFile: 0,
        ullTotalVirtual: 0,
        ullAvailVirtual: 0,
        ullAvailExtendedVirtual: 0,
    };
    let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
    (ok != 0).then(|| u32::try_from(status.ullTotalPhys / (1024 * 1024)).unwrap_or(u32::MAX))
}

#[cfg(not(windows))]
pub fn system_memory_mb() -> Option<u32> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    parse_meminfo_mb(&text)
}

#[cfg(not(windows))]
fn parse_meminfo_mb(text: &str) -> Option<u32> {
    let line = text.lines().find(|l| l.starts_with("MemTotal:"))?;
    let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    u32::try_from(kb / 1024).ok()
}

pub fn max_allowed_mb(system: Option<u32>) -> Option<u32> {
    system.map(|total| total.saturating_sub(RESERVE_MB).max(MIN_MAX_MB))
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    pub min_mb: Option<u32>,
    pub max_mb: Option<u32>,
    pub notice: Option<String>,
}

pub fn plan(server: &ManifestMemory, user_max: Option<u32>, system: Option<u32>) -> Plan {
    let allowed = max_allowed_mb(system);
    let mut notice = None;
    let mut max = user_max
        .or(server.max_mb)
        .map(|value| value.max(MIN_MAX_MB));
    if let (Some(value), Some(limit)) = (max, allowed)
        && value > limit
    {
        max = Some(limit);
        notice = Some(format!(
            "이 PC의 메모리가 부족해 게임 메모리를 {limit}MB로 줄였습니다"
        ));
    }
    let mut min = server.min_mb;
    if let Some(limit) = allowed {
        min = min.map(|value| value.min(limit));
    }
    if let (Some(value), Some(cap)) = (min, max) {
        min = Some(value.min(cap));
    }
    Plan {
        min_mb: min,
        max_mb: max,
        notice,
    }
}

pub fn jvm_args(plan: &Plan) -> Vec<String> {
    let mut args = Vec::new();
    if let Some(min) = plan.min_mb {
        args.push(format!("-Xms{min}M"));
    }
    if let Some(max) = plan.max_mb {
        args.push(format!("-Xmx{max}M"));
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(min: Option<u32>, max: Option<u32>) -> ManifestMemory {
        ManifestMemory {
            min_mb: min,
            max_mb: max,
        }
    }

    #[test]
    fn server_values_are_used_when_the_user_sets_nothing() {
        let p = plan(&server(Some(2048), Some(4096)), None, Some(16384));
        assert_eq!(
            (p.min_mb, p.max_mb, p.notice),
            (Some(2048), Some(4096), None)
        );
    }

    #[test]
    fn user_value_overrides_the_server_maximum() {
        let p = plan(&server(Some(2048), Some(4096)), Some(8192), Some(32768));
        assert_eq!(p.max_mb, Some(8192));
        assert_eq!(p.min_mb, Some(2048));
    }

    #[test]
    fn minimum_never_exceeds_the_maximum() {
        let p = plan(&server(Some(4096), Some(8192)), Some(2048), Some(32768));
        assert_eq!((p.min_mb, p.max_mb), (Some(2048), Some(2048)));
    }

    #[test]
    fn value_above_what_the_pc_can_give_is_reduced_with_a_notice() {
        let p = plan(&server(None, Some(16384)), None, Some(8192));
        assert_eq!(p.max_mb, Some(6144));
        assert!(p.notice.unwrap().contains("6144MB"));
    }

    #[test]
    fn tiny_pc_still_gets_the_floor() {
        assert_eq!(max_allowed_mb(Some(2048)), Some(MIN_MAX_MB));
        let p = plan(&server(None, Some(4096)), None, Some(2048));
        assert_eq!(p.max_mb, Some(MIN_MAX_MB));
    }

    #[test]
    fn unknown_system_memory_keeps_the_request_and_too_small_values_are_raised() {
        let p = plan(&server(None, Some(4096)), None, None);
        assert_eq!((p.max_mb, p.notice), (Some(4096), None));
        assert_eq!(
            plan(&server(None, None), Some(256), None).max_mb,
            Some(MIN_MAX_MB)
        );
    }

    #[test]
    fn nothing_requested_means_no_flags() {
        let p = plan(&server(None, None), None, Some(16384));
        assert!(jvm_args(&p).is_empty());
    }

    #[test]
    fn flags_follow_the_plan() {
        let p = Plan {
            min_mb: Some(1024),
            max_mb: Some(4096),
            notice: None,
        };
        assert_eq!(jvm_args(&p), ["-Xms1024M", "-Xmx4096M"]);
    }

    #[cfg(not(windows))]
    #[test]
    fn reads_total_from_meminfo() {
        assert_eq!(
            parse_meminfo_mb("MemTotal:       16384000 kB\nMemFree: 1 kB\n"),
            Some(16000)
        );
        assert_eq!(parse_meminfo_mb("nothing"), None);
    }
}
