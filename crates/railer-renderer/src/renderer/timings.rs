//! GPU time of each pass, measured with timestamps and read back a few frames later.

use std::sync::mpsc;

use super::passes::{PASS_COUNT, PASSES, Pass};

/// Enough for the frames the GPU has not finished yet. Without a free buffer, a frame is not
/// measured, so reading back never waits.
const READBACK_BUFFER_COUNT: usize = 4;
const QUERY_COUNT: u32 = PASS_COUNT as u32 * 2;
/// Weight of the newest measurement in the displayed value.
const SMOOTHING: f64 = 0.1;

struct Readback {
    buffer: wgpu::Buffer,
    measured_passes: Vec<Pass>,
    result: Result<(), wgpu::BufferAsyncError>,
}

pub struct PassTimings {
    query_set: wgpu::QuerySet,
    resolve_buffer: wgpu::Buffer,
    free_buffers: Vec<wgpu::Buffer>,
    readback_sender: mpsc::Sender<Readback>,
    readback_receiver: mpsc::Receiver<Readback>,
    milliseconds_per_tick: f64,
    /// Passes of the frame being encoded, in the order of their queries.
    measured_passes: Vec<Pass>,
    smoothed_milliseconds: [Option<f64>; PASS_COUNT],
}

/// Measures one pass of the list, which can be made of several wgpu passes: the time goes from the
/// beginning of the first one to the end of the last one.
#[derive(Clone, Copy)]
pub struct PassTimer<'a> {
    query_set: &'a wgpu::QuerySet,
    first_query: u32,
}

impl<'a> PassTimer<'a> {
    pub fn render(
        self,
        is_first: bool,
        is_last: bool,
    ) -> Option<wgpu::RenderPassTimestampWrites<'a>> {
        (is_first || is_last).then(|| wgpu::RenderPassTimestampWrites {
            query_set: self.query_set,
            beginning_of_pass_write_index: is_first.then_some(self.first_query),
            end_of_pass_write_index: is_last.then_some(self.first_query + 1),
        })
    }

    pub fn compute(
        self,
        is_first: bool,
        is_last: bool,
    ) -> Option<wgpu::ComputePassTimestampWrites<'a>> {
        (is_first || is_last).then(|| wgpu::ComputePassTimestampWrites {
            query_set: self.query_set,
            beginning_of_pass_write_index: is_first.then_some(self.first_query),
            end_of_pass_write_index: is_last.then_some(self.first_query + 1),
        })
    }
}

impl PassTimings {
    /// Returns nothing when the device was opened without timestamps.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let create_buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("pass timings"),
                size: wgpu::BufferAddress::from(QUERY_COUNT * wgpu::QUERY_SIZE),
                usage,
                mapped_at_creation: false,
            })
        };
        let (readback_sender, readback_receiver) = mpsc::channel();
        Some(Self {
            query_set: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("pass timings"),
                ty: wgpu::QueryType::Timestamp,
                count: QUERY_COUNT,
            }),
            resolve_buffer: create_buffer(
                wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            ),
            free_buffers: (0..READBACK_BUFFER_COUNT)
                .map(|_| create_buffer(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ))
                .collect(),
            readback_sender,
            readback_receiver,
            milliseconds_per_tick: f64::from(queue.get_timestamp_period()) / 1e6,
            measured_passes: Vec::new(),
            smoothed_milliseconds: [None; PASS_COUNT],
        })
    }

    /// Nothing for a pass that did not run in the last measured frame.
    pub fn milliseconds(&self, pass: Pass) -> Option<f64> {
        self.smoothed_milliseconds[pass as usize]
    }

    pub fn begin_frame(&mut self) {
        self.measured_passes.clear();
        while let Ok(readback) = self.readback_receiver.try_recv() {
            if readback.result.is_ok() {
                self.read_results(&readback);
                readback.buffer.unmap();
            }
            self.free_buffers.push(readback.buffer);
        }
    }

    fn read_results(&mut self, readback: &Readback) {
        let Ok(bytes) = readback.buffer.get_mapped_range(..) else {
            return;
        };
        let ticks: Vec<u64> = bytemuck::pod_collect_to_vec(&bytes[..]);
        for description in &PASSES {
            let smoothed = &mut self.smoothed_milliseconds[description.pass as usize];
            *smoothed = readback
                .measured_passes
                .iter()
                .position(|pass| *pass == description.pass)
                .map(|query| {
                    let elapsed_ticks = ticks[query * 2 + 1].saturating_sub(ticks[query * 2]);
                    let measured = elapsed_ticks as f64 * self.milliseconds_per_tick;
                    let previous = smoothed.unwrap_or(measured);
                    previous + (measured - previous) * SMOOTHING
                });
        }
    }

    /// Each pass can be measured once per frame.
    pub fn measure(&mut self, pass: Pass) -> Option<PassTimer<'_>> {
        if self.free_buffers.is_empty() {
            return None;
        }
        let first_query = self.measured_passes.len() as u32 * 2;
        self.measured_passes.push(pass);
        Some(PassTimer {
            query_set: &self.query_set,
            first_query,
        })
    }

    pub fn finish_encoding(&self, encoder: &mut wgpu::CommandEncoder) {
        if self.measured_passes.is_empty() {
            return;
        }
        let Some(buffer) = self.free_buffers.last() else {
            return;
        };
        let used_queries = self.measured_passes.len() as u32 * 2;
        encoder.resolve_query_set(&self.query_set, 0..used_queries, &self.resolve_buffer, 0);
        encoder.copy_buffer_to_buffer(
            &self.resolve_buffer,
            0,
            buffer,
            0,
            wgpu::BufferAddress::from(used_queries * wgpu::QUERY_SIZE),
        );
    }

    /// To be called after the submission that contains `finish_encoding`.
    pub fn request_results(&mut self) {
        if self.measured_passes.is_empty() {
            return;
        }
        let Some(buffer) = self.free_buffers.pop() else {
            return;
        };
        let sender = self.readback_sender.clone();
        let measured_passes = std::mem::take(&mut self.measured_passes);
        let mapped_buffer = buffer.clone();
        buffer.map_async(wgpu::MapMode::Read, .., move |result| {
            // Fails only when the renderer is gone.
            let _ = sender.send(Readback {
                buffer: mapped_buffer,
                measured_passes,
                result,
            });
        });
    }
}
