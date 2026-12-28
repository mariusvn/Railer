//! Automatic exposure, slow like the eye.
//!
//! The GPU counts the pixels of each frame per brightness, and the counts are read back a few frames
//! later, without waiting. The exposure is then chosen here, before a frame starts, so every pass
//! of that frame uses the same value. The delay is much shorter than the adaptation itself, and the
//! counts are absolute luminances, so an older one never makes the exposure oscillate.
//!
//! Shader module: exposure.wgsl alone.

use std::num::NonZeroU64;
use std::sync::mpsc;
use std::time::Duration;

use anyhow::Context;
use bytemuck::{Pod, Zeroable};
use glam::Vec2;

use super::timings::PassTimer;

// These must match shaders/exposure.wgsl.
const BIN_COUNT: usize = 256;
const LOWEST_LOG_LUMINANCE: f64 = -10.0;
const HIGHEST_LOG_LUMINANCE: f64 = 17.0;
/// Pixels, for one workgroup.
const WORKGROUP_COVERAGE: u32 = 16;

const HISTOGRAM_SIZE: u64 = (BIN_COUNT * size_of::<u32>()) as u64;

/// The darkest and the brightest pixels do not count: small lamps, or the sun.
const IGNORED_DARK_SHARE: f64 = 0.10;
const IGNORED_BRIGHT_SHARE: f64 = 0.05;
/// From a luminance in cd/m2 to the EV100 that a light meter gives, as a power of two: 100 / 12.5.
const METER_LOG_CALIBRATION: f64 = 3.0;

/// Seconds to cover about two thirds of a change.
const ADAPTATION_TO_BRIGHT_SECONDS: f64 = 0.6;
const ADAPTATION_TO_DARK_SECONDS: f64 = 2.5;

/// Lux on an open ground under a clear sky, as base-2 logarithms, for the vertical part of the direction
/// to the sun.
const DAYLIGHT: [(f64, f64); 7] = [
    (-0.2, -3.8),
    (-0.1, 1.6),
    (-0.05, 7.2),
    (0.0, 9.6),
    (0.09, 12.3),
    (0.5, 15.7),
    (1.0, 16.9),
];
/// From lux on a grey ground to its luminance: 0.2 / pi.
const GROUND_LOG_LUMINANCE: f64 = -3.97;
/// Stops below an open ground from which a place is dark for the time of the day. The shade of a street
/// or an overcast sky are above.
const DARK_PLACE_STOPS: f64 = 4.0;
/// How much of the missing light stays visible, before `ExposureSettings::kept_darkness` limits it.
const KEPT_DARKNESS_SHARE: f64 = 0.4;

/// The part of the image that decides of the exposure: an ellipse.
#[derive(Clone, Copy, Debug)]
pub struct MeteringArea {
    /// From (0, 0) at the top left corner of the image to (1, 1).
    pub center: Vec2,
    pub half_size: Vec2,
    /// From 0 to 1, where 1 is the weight inside the ellipse.
    pub outside_weight: f32,
}

impl Default for MeteringArea {
    fn default() -> Self {
        Self {
            center: Vec2::splat(0.5),
            half_size: Vec2::splat(0.3),
            outside_weight: 0.25,
        }
    }
}

#[derive(Clone, Copy)]
pub struct ExposureSettings {
    /// Stops. Positive makes the image brighter.
    pub compensation: f64,
    pub minimum_ev100: f64,
    /// Not below the minimum.
    pub maximum_ev100: f64,
    /// Stops that a dark place keeps at most, by day, once the eyes are used to it.
    pub kept_darkness: f64,
    /// Vertical part of the direction to the sun.
    pub sun_height: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MeteringUniforms {
    area_center: Vec2,
    area_half_size: Vec2,
    outside_weight: f32,
    exposure: f32,
    padding: Vec2,
}

const UNIFORMS_SIZE: u64 = size_of::<MeteringUniforms>() as u64;

struct Readback {
    buffer: wgpu::Buffer,
    measurement: u64,
    result: Result<(), wgpu::BufferAsyncError>,
}

pub struct Exposure {
    uniform_buffer: wgpu::Buffer,
    histogram_buffer: wgpu::Buffer,
    bind_group_layout: wgpu::BindGroupLayout,
    /// As many as frames the GPU has not finished yet, at most.
    free_buffers: Vec<wgpu::Buffer>,
    /// Filled by the frame being encoded.
    pending_buffer: Option<wgpu::Buffer>,
    readback_sender: mpsc::Sender<Readback>,
    readback_receiver: mpsc::Receiver<Readback>,
    requested_measurements: u64,
    /// Older ones are ignored when they arrive.
    oldest_valid_measurement: u64,
    /// The latest EV100 measured, before the compensation and the limits.
    metered_ev100: Option<f64>,
    adapted_ev100: Option<f64>,
}

impl Exposure {
    pub fn new(device: &wgpu::Device) -> Self {
        let create_buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let layout_entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty,
            count: None,
        };
        let buffer_type = |ty, size| wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: NonZeroU64::new(size),
        };
        let (readback_sender, readback_receiver) = mpsc::channel();
        Self {
            uniform_buffer: create_buffer(
                "metering",
                UNIFORMS_SIZE,
                wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            ),
            histogram_buffer: create_buffer(
                "histogram",
                HISTOGRAM_SIZE,
                wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_SRC
                    | wgpu::BufferUsages::COPY_DST,
            ),
            bind_group_layout: device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("exposure"),
                entries: &[
                    layout_entry(
                        0,
                        buffer_type(wgpu::BufferBindingType::Uniform, UNIFORMS_SIZE),
                    ),
                    layout_entry(
                        1,
                        wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: false },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                    ),
                    layout_entry(
                        2,
                        buffer_type(
                            wgpu::BufferBindingType::Storage { read_only: false },
                            HISTOGRAM_SIZE,
                        ),
                    ),
                ],
            }),
            free_buffers: Vec::new(),
            pending_buffer: None,
            readback_sender,
            readback_receiver,
            requested_measurements: 0,
            oldest_valid_measurement: 0,
            metered_ev100: None,
            adapted_ev100: None,
        }
    }

    /// To be called again when the shader changes. `module` holds exposure.wgsl.
    pub fn create_pipeline(
        &self,
        device: &wgpu::Device,
        module: &wgpu::ShaderModule,
    ) -> wgpu::ComputePipeline {
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("exposure"),
            bind_group_layouts: &[Some(&self.bind_group_layout)],
            immediate_size: 0,
        });
        device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("exposure"),
            layout: Some(&layout),
            module,
            entry_point: Some("compute_histogram"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        })
    }

    /// Moves the exposure towards the latest measured brightness, and returns its EV100. To be called
    /// once before a frame of the window, while the automatic exposure is on. Returns nothing as long
    /// as no frame was measured: the fixed exposure of the profile is used until then.
    pub fn adapt(&mut self, elapsed: Duration, settings: &ExposureSettings) -> Option<f64> {
        self.read_results();
        let target = limited(self.metered_ev100?, settings);
        // The first measurement is taken at once: there is nothing to adapt from.
        let current = self.adapted_ev100.unwrap_or(target);
        let adaptation_seconds = if target > current {
            ADAPTATION_TO_BRIGHT_SECONDS
        } else {
            ADAPTATION_TO_DARK_SECONDS
        };
        let remaining = (-elapsed.as_secs_f64() / adaptation_seconds).exp();
        self.adapted_ev100 = Some(target + (current - target) * remaining);
        self.adapted_ev100
    }

    /// The next `adapt` jumps to the measured brightness. For a sudden change of place, or when the
    /// automatic exposure is switched on.
    pub fn restart(&mut self) {
        self.metered_ev100 = None;
        self.adapted_ev100 = None;
        // The measurements still on their way show the previous place.
        self.oldest_valid_measurement = self.requested_measurements;
    }

    /// Waits for the measurement of the frame just submitted, after `request_results`, and returns the
    /// EV100 the eye would settle on. For screenshots: it does not depend on the previous frames,
    /// and leaves the adaptation of the window as it is.
    pub fn measure_now(
        &mut self,
        device: &wgpu::Device,
        settings: &ExposureSettings,
    ) -> anyhow::Result<f64> {
        let window_metering = self.metered_ev100.take();
        self.oldest_valid_measurement = self.requested_measurements.saturating_sub(1);
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .context("the graphics card did not finish measuring the brightness")?;
        self.read_results();
        let metered = std::mem::replace(&mut self.metered_ev100, window_metering);
        Ok(limited(
            metered.context("the brightness of the image was not measured")?,
            settings,
        ))
    }

    fn read_results(&mut self) {
        while let Ok(readback) = self.readback_receiver.try_recv() {
            if readback.result.is_ok() {
                if let Ok(bytes) = readback.buffer.get_mapped_range(..) {
                    let counts: Vec<u32> = bytemuck::pod_collect_to_vec(&bytes[..]);
                    if readback.measurement >= self.oldest_valid_measurement
                        && let Some(log_luminance) = average_log_luminance(&counts)
                    {
                        self.oldest_valid_measurement = readback.measurement;
                        self.metered_ev100 = Some(log_luminance + METER_LOG_CALIBRATION);
                    }
                }
                readback.buffer.unmap();
            }
            self.free_buffers.push(readback.buffer);
        }
    }

    /// Measures an image drawn with this exposure, a factor from cd/m2 to the values of the image.
    #[expect(
        clippy::too_many_arguments,
        reason = "each one comes from a different place"
    )]
    pub fn encode(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        pipeline: &wgpu::ComputePipeline,
        color_view: &wgpu::TextureView,
        exposure: f32,
        metering_area: &MeteringArea,
        timer: Option<PassTimer<'_>>,
    ) {
        let uniforms = MeteringUniforms {
            area_center: metering_area.center,
            area_half_size: metering_area.half_size,
            outside_weight: metering_area.outside_weight,
            exposure,
            padding: Vec2::ZERO,
        };
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));
        encoder.clear_buffer(&self.histogram_buffer, 0, None);
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("exposure"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(color_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self.histogram_buffer.as_entire_binding(),
                },
            ],
        });
        let size = color_view.texture().size();
        let mut compute_pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("exposure"),
            timestamp_writes: timer.and_then(|timer| timer.compute(true, true)),
        });
        compute_pass.set_pipeline(pipeline);
        compute_pass.set_bind_group(0, &bind_group, &[]);
        compute_pass.dispatch_workgroups(
            size.width.div_ceil(WORKGROUP_COVERAGE),
            size.height.div_ceil(WORKGROUP_COVERAGE),
            1,
        );
        drop(compute_pass);

        let buffer = self.free_buffers.pop().unwrap_or_else(|| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("histogram readback"),
                size: HISTOGRAM_SIZE,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            })
        });
        encoder.copy_buffer_to_buffer(&self.histogram_buffer, 0, &buffer, 0, HISTOGRAM_SIZE);
        self.pending_buffer = Some(buffer);
    }

    /// To be called after the submission that contains `encode`.
    pub fn request_results(&mut self) {
        let Some(buffer) = self.pending_buffer.take() else {
            return;
        };
        let measurement = self.requested_measurements;
        self.requested_measurements += 1;
        let sender = self.readback_sender.clone();
        let mapped_buffer = buffer.clone();
        buffer.map_async(wgpu::MapMode::Read, .., move |result| {
            // Fails only when the renderer is gone.
            let _ = sender.send(Readback {
                buffer: mapped_buffer,
                measurement,
                result,
            });
        });
    }
}

/// Of an open ground.
fn daylight_ev100(sun_height: f64) -> f64 {
    let end = DAYLIGHT
        .iter()
        .position(|(height, _)| *height > sun_height)
        .unwrap_or(DAYLIGHT.len() - 1)
        .max(1);
    let ((low, dark), (high, bright)) = (DAYLIGHT[end - 1], DAYLIGHT[end]);
    let share = ((sun_height - low) / (high - low)).clamp(0.0, 1.0);
    dark + (bright - dark) * share + GROUND_LOG_LUMINANCE + METER_LOG_CALIBRATION
}

fn limited(metered_ev100: f64, settings: &ExposureSettings) -> f64 {
    let missing_stops = daylight_ev100(settings.sun_height) - DARK_PLACE_STOPS - metered_ev100;
    let kept_darkness = if missing_stops > 0.0 && settings.kept_darkness > 0.0 {
        let share = KEPT_DARKNESS_SHARE * missing_stops / settings.kept_darkness;
        settings.kept_darkness * -(-share).exp_m1()
    } else {
        0.0
    };
    (metered_ev100 + kept_darkness - settings.compensation)
        .max(settings.minimum_ev100)
        .min(settings.maximum_ev100)
}

/// Average of the logarithms, without the darkest and brightest pixels. Nothing for an empty image.
fn average_log_luminance(counts: &[u32]) -> Option<f64> {
    let total: f64 = counts.iter().map(|count| f64::from(*count)).sum();
    let darkest_kept = total * IGNORED_DARK_SHARE;
    let brightest_kept = total * (1.0 - IGNORED_BRIGHT_SHARE);
    let mut counted = 0.0;
    let mut kept = 0.0;
    let mut kept_sum = 0.0;
    for (bin, count) in counts.iter().enumerate() {
        let next_counted = counted + f64::from(*count);
        let kept_count = (next_counted.min(brightest_kept) - counted.max(darkest_kept)).max(0.0);
        kept += kept_count;
        kept_sum += kept_count * bin as f64;
        counted = next_counted;
    }
    let share = kept_sum / kept / (BIN_COUNT - 1) as f64;
    (total > 0.0)
        .then_some(LOWEST_LOG_LUMINANCE + share * (HIGHEST_LOG_LUMINANCE - LOWEST_LOG_LUMINANCE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_dark_places_by_day_stay_dark() {
        let settings = |sun_height| ExposureSettings {
            compensation: 1.0,
            minimum_ev100: -3.0,
            maximum_ev100: 16.0,
            kept_darkness: 2.0,
            sun_height,
        };
        // At noon: a street, then under a slab.
        assert_eq!(limited(14.5, &settings(0.9)), 13.5);
        let under_slab = limited(8.5, &settings(0.9)) - 7.5;
        assert!((0.8..1.6).contains(&under_slab), "{under_slab}");
        // An open landscape after sunset.
        assert_eq!(limited(6.0, &settings(-0.03)), 5.0);
        assert_eq!(limited(-2.0, &settings(-0.5)), -3.0);
    }

    #[test]
    fn small_lamps_and_deep_shadows_do_not_change_the_exposure() {
        let mut counts = [0; BIN_COUNT];
        counts[100] = 500;
        counts[102] = 500;
        let expected = average_log_luminance(&counts).unwrap();
        let bin_101 =
            LOWEST_LOG_LUMINANCE + 101.0 / 255.0 * (HIGHEST_LOG_LUMINANCE - LOWEST_LOG_LUMINANCE);
        // The trimming is not symmetrical, so the average is not exactly in the middle.
        assert!((expected - bin_101).abs() < 0.01, "{expected}");

        counts[0] = 30;
        counts[255] = 30;
        let measured = average_log_luminance(&counts).unwrap();
        assert!((measured - expected).abs() < 0.01, "{measured}");

        assert_eq!(average_log_luminance(&[0; BIN_COUNT]), None);
    }
}
