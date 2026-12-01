//! Recent frames and the statistics that the UI shows.

use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

use teraranger_evo::{Reading, mini::Frame};

/// Time span of the history chart.
pub const CHART_WINDOW: Duration = Duration::from_secs(10);

/// Time span of the statistics (frame rate, mean, noise).
const STATS_WINDOW: Duration = Duration::from_secs(2);

/// Statistics of one pixel over the statistics window.
#[derive(Debug, Clone, Copy)]
pub struct PixelStats {
    /// Mean distance in millimeters. `None` if the window has no distance.
    pub mean_mm: Option<f64>,
    /// Standard deviation of the distance in millimeters. `None` with fewer than 2 distances.
    pub std_dev_mm: Option<f64>,
    /// Number of frames in the window.
    pub frames: usize,
    /// Number of frames in the window with a distance (not a special value).
    pub valid: usize,
}

/// Frames of the last [`CHART_WINDOW`], oldest first.
#[derive(Debug, Default)]
pub struct History {
    /// Arrival time and pixel values of each frame. All frames have the same pixel count.
    frames: VecDeque<(Instant, Frame)>,
}

impl History {
    /// Adds a frame and removes frames older than [`CHART_WINDOW`].
    pub fn push(&mut self, frame: Frame, at: Instant) {
        self.frames.push_back((at, frame));
        while self
            .frames
            .front()
            .is_some_and(|(t, _)| at.duration_since(*t) > CHART_WINDOW)
        {
            self.frames.pop_front();
        }
    }

    /// Removes all frames. Call it when the pixel mode changes.
    pub fn clear(&mut self) {
        self.frames.clear();
    }

    /// Returns the newest frame.
    pub fn latest(&self) -> Option<&Frame> {
        self.frames.back().map(|(_, frame)| frame)
    }

    /// Returns the measured frame rate over the statistics window, in frames per second.
    pub fn frame_rate(&self, now: Instant) -> Option<f64> {
        let recent: Vec<Instant> = self.recent(now).map(|(t, _)| *t).collect();
        let (first, last) = (recent.first()?, recent.last()?);
        let span = last.duration_since(*first).as_secs_f64();

        (span > 0.0).then(|| count(recent.len().saturating_sub(1)) / span)
    }

    /// Returns the statistics of pixel `index` over the statistics window.
    pub fn pixel_stats(&self, index: usize, now: Instant) -> PixelStats {
        let readings: Vec<Reading> = self
            .recent(now)
            .filter_map(|(_, f)| pixel(f, index))
            .collect();
        let distances: Vec<f64> = readings
            .iter()
            .filter_map(|r| r.millimeters())
            .map(f64::from)
            .collect();

        PixelStats {
            mean_mm: mean(&distances),
            std_dev_mm: std_dev(&distances),
            frames: readings.len(),
            valid: distances.len(),
        }
    }

    /// Returns the chart points of pixel `index`: (seconds before `now`, meters).
    ///
    /// Special values have no point.
    pub fn series(&self, index: usize, now: Instant) -> Vec<(f64, f64)> {
        self.frames
            .iter()
            .filter_map(|(t, f)| {
                let mm = pixel(f, index)?.millimeters()?;
                Some((
                    -now.duration_since(*t).as_secs_f64(),
                    f64::from(mm) / 1000.0,
                ))
            })
            .collect()
    }

    /// Returns the frames of the statistics window.
    fn recent(&self, now: Instant) -> impl Iterator<Item = &(Instant, Frame)> {
        self.frames
            .iter()
            .filter(move |(t, _)| now.duration_since(*t) <= STATS_WINDOW)
    }
}

/// Returns pixel `index` of `frame`, or `None` if the frame has fewer pixels.
fn pixel(frame: &Frame, index: usize) -> Option<Reading> {
    frame.readings().get(index).copied()
}

/// Converts a sample count to `f64`. Counts here stay far below 2^32, so it is exact.
fn count(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}

/// Returns the arithmetic mean, or `None` for no values.
fn mean(values: &[f64]) -> Option<f64> {
    (!values.is_empty()).then(|| values.iter().sum::<f64>() / count(values.len()))
}

/// Returns the sample standard deviation, or `None` for fewer than 2 values.
fn std_dev(values: &[f64]) -> Option<f64> {
    let mean = mean(values)?;
    let n = values.len();
    let sum_sq: f64 = values.iter().map(|v| (v - mean).powi(2)).sum();

    (n > 1).then(|| (sum_sq / count(n.saturating_sub(1))).sqrt())
}
