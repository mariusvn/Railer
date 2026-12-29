//! The test of a run at any speed, such as 400 km/h: drives the camera along the path of the trip,
//! whatever the train does, and measures every frame.

use std::time::Duration;

use glam::DVec3;
use railer_sim::track::{Path, Track};
use serde::{Deserialize, Serialize};

use railer_renderer::scene::Camera;

const EYE_HEIGHT: f64 = 2.5;
/// Metres to the point that the camera looks at.
const LOOK_AHEAD: f64 = 100.0;
/// The camera waits at the start during these frames, which the jump there makes longer.
const WARM_UP_FRAME_COUNT: u32 = 20;
/// At 400 km/h and 200 frames per second. The run itself then takes no memory.
const EXPECTED_FRAMES_PER_METRE: f64 = 2.0;
const LISTED_SLOW_FRAMES: usize = 50;

fn default_target() -> f64 {
    60.0
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FastRunRequest {
    pub speed_kilometres_per_hour: f64,
    /// Frames that take more than twice its time are listed.
    #[serde(default = "default_target")]
    pub target_frames_per_second: f64,
}

struct Frame {
    /// Along the path.
    distance: f64,
    milliseconds: f64,
    longest_step: (&'static str, f64),
}

pub struct FastRun {
    /// Metres per second.
    pub speed: f64,
    /// Along the path.
    pub distance: f64,
    target_milliseconds: f64,
    warm_up_frame_count: u32,
    frames: Vec<Frame>,
    first_late_tile_count: usize,
    late_tile_count: usize,
    largest_detail_bytes: u64,
    pub is_over: bool,
    /// On the graphics card, in bytes, at the start and at the end.
    pub graphics_memory: [Option<u64>; 2],
}

#[derive(Debug, Serialize)]
pub struct FastRunSummary {
    pub is_over: bool,
    /// Metres along the path.
    pub distance: f64,
    pub path_length: f64,
    pub speed_kilometres_per_hour: f64,
    pub frame_count: usize,
    pub median_ms: f64,
    pub percentile_99_ms: f64,
    pub worst_ms: f64,
    pub target_ms: f64,
    /// Beyond twice the target.
    pub slow_frame_count: usize,
    /// The slowest ones first.
    pub slow_frames: Vec<SlowFrame>,
    pub late_tiles: usize,
    pub largest_detailed_megabytes: f64,
    pub graphics_memory_megabytes: [Option<f64>; 2],
}

#[derive(Debug, Serialize)]
pub struct SlowFrame {
    pub milliseconds: f64,
    /// On the processor, with its milliseconds.
    pub longest_step: (&'static str, f64),
    pub distance: f64,
    pub position: DVec3,
}

impl FastRun {
    pub fn new(request: &FastRunRequest, path_length: f64, graphics_memory: Option<u64>) -> Self {
        Self {
            speed: request.speed_kilometres_per_hour / 3.6,
            distance: 0.0,
            target_milliseconds: 1000.0 / request.target_frames_per_second,
            warm_up_frame_count: 0,
            frames: Vec::with_capacity((path_length * EXPECTED_FRAMES_PER_METRE) as usize),
            first_late_tile_count: 0,
            late_tile_count: 0,
            largest_detail_bytes: 0,
            is_over: false,
            graphics_memory: [graphics_memory, None],
        }
    }

    /// Runs once per frame, with the time that the previous one took and its longest step. Returns true
    /// at the end.
    pub fn advance(
        &mut self,
        frame_time: Duration,
        path_length: f64,
        late_tile_count: usize,
        detail_bytes: u64,
        longest_step: (&'static str, f64),
    ) -> bool {
        if self.warm_up_frame_count < WARM_UP_FRAME_COUNT {
            self.warm_up_frame_count += 1;
            self.first_late_tile_count = late_tile_count;
            self.late_tile_count = late_tile_count;
            return false;
        }
        self.frames.push(Frame {
            distance: self.distance,
            milliseconds: frame_time.as_secs_f64() * 1000.0,
            longest_step,
        });
        self.late_tile_count = late_tile_count;
        self.largest_detail_bytes = self.largest_detail_bytes.max(detail_bytes);
        self.distance += self.speed * frame_time.as_secs_f64();
        self.is_over = self.distance >= path_length;
        self.is_over
    }

    pub fn place_camera(&self, camera: &mut Camera, path: &Path, track: &Track) {
        let pose = path.pose_at(track, self.distance);
        camera.position = pose.position + DVec3::Y * EYE_HEIGHT;
        camera.look_at(camera.position + pose.forward() * LOOK_AHEAD);
    }

    pub fn summary(&self, path: &Path, track: &Track) -> FastRunSummary {
        let mut slowest: Vec<&Frame> = self.frames.iter().collect();
        slowest.sort_by(|first, second| second.milliseconds.total_cmp(&first.milliseconds));
        // Among the frames, from the fastest to the slowest.
        let time_at = |share: f64| {
            let last = slowest.len().saturating_sub(1);
            let from_slowest = last - (last as f64 * share).round() as usize;
            slowest
                .get(from_slowest)
                .map_or(0.0, |frame| frame.milliseconds)
        };
        let slow_frame_count =
            slowest.partition_point(|frame| frame.milliseconds > 2.0 * self.target_milliseconds);
        let megabytes = |bytes: u64| bytes as f64 / f64::from(1 << 20);
        FastRunSummary {
            is_over: self.is_over,
            distance: self.distance,
            path_length: path.length(),
            speed_kilometres_per_hour: self.speed * 3.6,
            frame_count: self.frames.len(),
            median_ms: time_at(0.5),
            percentile_99_ms: time_at(0.99),
            worst_ms: time_at(1.0),
            target_ms: self.target_milliseconds,
            slow_frame_count,
            slow_frames: slowest[..slow_frame_count.min(LISTED_SLOW_FRAMES)]
                .iter()
                .map(|frame| SlowFrame {
                    milliseconds: frame.milliseconds,
                    longest_step: frame.longest_step,
                    distance: frame.distance,
                    position: path.pose_at(track, frame.distance).position,
                })
                .collect(),
            late_tiles: self.late_tile_count - self.first_late_tile_count,
            largest_detailed_megabytes: megabytes(self.largest_detail_bytes),
            graphics_memory_megabytes: self.graphics_memory.map(|bytes| bytes.map(megabytes)),
        }
    }
}

#[cfg(test)]
mod tests {
    use railer_sim::format::track::SegmentId;
    use railer_sim::track::{Direction, TrackPosition};

    use super::*;
    use railer_scenery::terrain::test_support::test_route;

    #[test]
    fn slow_frames_are_listed_with_their_place() {
        let (_, track, _) = test_route();
        let origin = TrackPosition {
            segment: SegmentId(1),
            distance: 0.0,
        };
        let path = Path::find(&track, origin, Direction::Forward, &[]).unwrap();
        let request = FastRunRequest {
            speed_kilometres_per_hour: 36.0,
            target_frames_per_second: 50.0,
        };
        let mut run = FastRun::new(&request, path.length(), None);
        for _ in 0..WARM_UP_FRAME_COUNT {
            assert!(!run.advance(Duration::from_secs(5), path.length(), 4, 0, ("", 0.0)));
        }
        for index in 0..100 {
            let milliseconds = if index == 50 { 100 } else { 10 };
            let frame_time = Duration::from_millis(milliseconds);
            assert!(!run.advance(frame_time, path.length(), 5, 0, ("", 0.0)));
        }
        let summary = run.summary(&path, &track);
        assert_eq!(summary.frame_count, 100);
        assert_eq!(summary.late_tiles, 1);
        assert_eq!((summary.median_ms, summary.worst_ms), (10.0, 100.0));
        assert_eq!(summary.percentile_99_ms, 10.0);
        assert_eq!(summary.slow_frame_count, 1);
        // 50 frames of 10 cm.
        assert!((summary.slow_frames[0].distance - 5.0).abs() < 1e-9);
        assert!((summary.distance - 10.9).abs() < 1e-9);
    }
}
