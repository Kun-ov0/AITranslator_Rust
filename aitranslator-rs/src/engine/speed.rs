//! 翻译速度统计：按「条/秒」显示，采用最近 3 秒的滚动窗口。
//!
//! 一条 = 一个翻译条目（KV/Tpp 的一个 key、Srt 的一条字幕、Txt 的一行）。
//! 一个批量任务完成时一次记入批内全部条目；超过 3 秒的完成记录会从窗口滑出，
//! 因此长时间无新条目完成时速度会回落到 0。

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// 显示速度使用的滚动窗口长度。
pub const SPEED_WINDOW: Duration = Duration::from_secs(3);

#[derive(Clone, Debug)]
pub struct SpeedMeter {
    window: Duration,
    started: Instant,
    /// (完成时刻, 该次完成的条目数)，按时间升序。
    samples: VecDeque<(Instant, usize)>,
    window_entries: usize,
}

impl Default for SpeedMeter {
    fn default() -> Self {
        Self::new()
    }
}

impl SpeedMeter {
    pub fn new() -> Self {
        Self::with_start(Instant::now(), SPEED_WINDOW)
    }

    pub fn with_start(started: Instant, window: Duration) -> Self {
        Self {
            window,
            started,
            samples: VecDeque::new(),
            window_entries: 0,
        }
    }

    /// 记入完成条目并返回当前速度（条/秒）。
    pub fn record(&mut self, entries: usize) -> f64 {
        self.record_at(entries, Instant::now())
    }

    /// 不新增条目，仅按当前时刻刷新滚动窗口后的速度（定时心跳用）。
    pub fn tick(&mut self) -> f64 {
        self.rate_at(Instant::now())
    }

    pub fn record_at(&mut self, entries: usize, now: Instant) -> f64 {
        self.prune(now);
        if entries > 0 {
            self.samples.push_back((now, entries));
            self.window_entries += entries;
        }
        self.rate_at(now)
    }

    pub fn rate_at(&mut self, now: Instant) -> f64 {
        self.prune(now);
        if self.window_entries == 0 {
            return 0.0;
        }
        // 启动不足 3 秒时按实际启动时长计算，避免第一条结果被 3 秒窗口压得过低；
        // 满 3 秒后固定除以 3 秒，窗口内旧记录滑出时速度自然下降。
        let span = now
            .saturating_duration_since(self.started)
            .min(self.window)
            .as_secs_f64();
        if span <= 0.0 {
            return 0.0;
        }
        self.window_entries as f64 / span
    }

    fn prune(&mut self, now: Instant) {
        let Some(cutoff) = now.checked_sub(self.window) else {
            return;
        };
        while let Some(&(stamp, count)) = self.samples.front() {
            if stamp <= cutoff {
                self.samples.pop_front();
                self.window_entries -= count;
            } else {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_uses_only_last_three_seconds() {
        let base = Instant::now();
        let mut meter = SpeedMeter::with_start(base, SPEED_WINDOW);

        // 启动 0.5 秒完成 2 条：按 0.5 秒算，4 条/秒
        assert!((meter.record_at(2, base + Duration::from_millis(500)) - 4.0).abs() < 1e-9);
        // 1.5 秒再完成 4 条：窗口内共 6 条，按 1.5 秒算 = 4 条/秒
        assert!((meter.record_at(4, base + Duration::from_millis(1500)) - 4.0).abs() < 1e-9);
        // 3.5 秒：0.5 秒那条滑出，剩 1.5 秒的 4 条，满窗口 3 秒 = 1.333...
        let rate = meter.rate_at(base + Duration::from_millis(3500));
        assert!((rate - 4.0 / 3.0).abs() < 1e-9, "rate={rate}");
        // 4.5 秒：两条都滑出，速度归零
        assert_eq!(meter.rate_at(base + Duration::from_millis(4500)), 0.0);
        // 5 秒后新完成 1 条：最近 3 秒 1 条 / 3 秒
        let rate = meter.record_at(1, base + Duration::from_secs(5));
        assert!((rate - 1.0 / 3.0).abs() < 1e-9, "rate={rate}");
    }

    #[test]
    fn burst_counts_each_entry_in_batch() {
        let base = Instant::now();
        let mut meter = SpeedMeter::with_start(base, SPEED_WINDOW);
        // 1 秒时一次批量完成 10 条：10 条/秒
        assert!((meter.record_at(10, base + Duration::from_secs(1)) - 10.0).abs() < 1e-9);
        // tick 不新增条目，只刷新窗口
        assert!((meter.rate_at(base + Duration::from_secs(2)) - 5.0).abs() < 1e-9);
        assert_eq!(meter.rate_at(base + Duration::from_secs(4)), 0.0);
    }

    #[test]
    fn zero_entries_does_not_change_rate_until_expired() {
        let base = Instant::now();
        let mut meter = SpeedMeter::with_start(base, SPEED_WINDOW);
        meter.record_at(3, base + Duration::from_secs(1));
        let rate = meter.record_at(0, base + Duration::from_millis(2500));
        // 启动 2.5 秒仍不足 3 秒，3 条 / 2.5 秒 = 1.2
        assert!((rate - 1.2).abs() < 1e-9, "rate={rate}");
    }
}
