//! `StepInput` and `StepOutput` as flat lists of numbers. The lengths come from the declaration, so
//! that both sides agree on the place of everything.

use railer_train::{
    Activity, CabLamp, SafetyStop, ShortText, StepInput, StepOutput, Value, VehicleDeclaration,
    WheelState,
};

/// Room for the lists of variable length.
const MOST_MOVED_CONTROLS: usize = 32;
const MOST_EVENTS: usize = 64;
/// Step, speed, line voltage, leading, train length.
const INPUT_HEADER: usize = 5;

#[derive(Clone, Copy, Debug)]
pub struct Layout {
    controls: usize,
    wheel_groups: usize,
    pipes: usize,
    train_lines: usize,
    values: usize,
    reasons: usize,
}

impl Layout {
    pub fn new(declaration: &VehicleDeclaration) -> Self {
        Self {
            controls: declaration.controls.len(),
            wheel_groups: declaration.wheel_groups.len(),
            pipes: declaration.pipes.len(),
            train_lines: declaration.train_lines.len(),
            values: declaration.values.len(),
            reasons: declaration.reasons.len(),
        }
    }

    pub fn input_length(&self) -> usize {
        INPUT_HEADER + self.controls + 3 * self.wheel_groups + self.pipes + self.train_lines
    }

    pub fn output_length(&self) -> usize {
        // Wheels, track brake, pipes, current, moved controls, refusal, events, values, lines,
        // blocked by, safety stop, activity, failure.
        3 * self.wheel_groups
            + 1
            + 2 * self.pipes
            + 1
            + (1 + 2 * MOST_MOVED_CONTROLS)
            + 1
            + (1 + MOST_EVENTS)
            + 2 * self.values
            + self.train_lines
            + self.reasons
            + 1
            + 4
            + 1
    }

    /// `numbers` has `input_length` entries.
    pub fn write_input(&self, input: &StepInput, numbers: &mut [f64]) {
        let mut writer = Writer(numbers);
        writer.put(
            INPUT_HEADER,
            [
                input.step_seconds,
                input.speed,
                input.line_voltage_volts,
                flag(input.is_leading),
                input.train_length,
            ],
        );
        writer.put(self.controls, input.controls.iter().copied());
        writer.put(
            3 * self.wheel_groups,
            input.wheels.iter().flat_map(|wheels| {
                [
                    wheels.slip_speed,
                    wheels.driving_newtons,
                    wheels.braking_newtons,
                ]
            }),
        );
        writer.put(self.pipes, input.pipes_bar.iter().copied());
        writer.put(self.train_lines, input.train_lines.iter().copied());
    }

    /// `numbers` has `input_length` entries. `wheels` is room that is kept from step to step.
    pub fn read_input<'a>(
        &self,
        numbers: &'a [f64],
        wheels: &'a mut Vec<WheelState>,
    ) -> StepInput<'a> {
        let mut reader = Reader(numbers);
        let header = reader.take(INPUT_HEADER);
        let controls = reader.take(self.controls);
        wheels.clear();
        wheels.extend(
            reader
                .take(3 * self.wheel_groups)
                .as_chunks::<3>()
                .0
                .iter()
                .map(|numbers| WheelState {
                    slip_speed: numbers[0],
                    driving_newtons: numbers[1],
                    braking_newtons: numbers[2],
                }),
        );
        StepInput {
            step_seconds: header[0],
            speed: header[1],
            line_voltage_volts: header[2],
            is_leading: header[3] != 0.0,
            train_length: header[4],
            controls,
            wheels,
            pipes_bar: reader.take(self.pipes),
            train_lines: reader.take(self.train_lines),
        }
    }

    /// `numbers` has `output_length` entries.
    pub fn write_output(&self, output: &StepOutput, numbers: &mut [f64]) {
        let mut writer = Writer(numbers);
        writer.put(
            3 * self.wheel_groups,
            output.wheels.iter().flat_map(|effort| {
                [
                    effort.driving_newtons,
                    effort.braking_newtons,
                    effort.sanded_share,
                ]
            }),
        );
        writer.put(1, [output.track_brake_newtons]);
        writer.put(
            2 * self.pipes,
            output
                .pipe_flows
                .iter()
                .flat_map(|flow| [flow.source_bar, flow.rate_per_second]),
        );
        writer.put(1, [output.line_current_amperes]);
        // The counts are the real ones: the reader refuses a list that did not fit.
        writer.put(1, [output.moved_controls.len() as f64]);
        writer.put(
            2 * MOST_MOVED_CONTROLS,
            output
                .moved_controls
                .iter()
                .flat_map(|&(control, position)| [control as f64, position]),
        );
        writer.put(1, [output.refusal.map_or(-1.0, |reason| reason as f64)]);
        writer.put(1, [output.events.len() as f64]);
        writer.put(MOST_EVENTS, output.events.iter().map(|&event| event as f64));
        writer.put(
            2 * self.values,
            output.values.iter().flat_map(|&value| write_value(value)),
        );
        writer.put(self.train_lines, output.train_lines.iter().copied());
        writer.put(
            self.reasons,
            output
                .blocked_by
                .iter()
                .map(|&is_blocking| flag(is_blocking)),
        );
        writer.put(
            1,
            [match output.safety_stop {
                None => 0.0,
                Some(SafetyStop::NotAcknowledged) => 1.0,
                Some(SafetyStop::ClosedSignalPassed) => 2.0,
                Some(SafetyStop::TooFast) => 3.0,
                Some(SafetyStop::BrakingTooWeak) => 4.0,
                Some(SafetyStop::Vigilance) => 5.0,
                Some(SafetyStop::PowerLost) => 6.0,
                Some(SafetyStop::EmergencyButton) => 7.0,
            }],
        );
        writer.put(
            4,
            output.activity.map_or([0.0; 4], |activity| {
                [
                    1.0,
                    activity.reason as f64,
                    f64::from(activity.step),
                    f64::from(activity.step_count),
                ]
            }),
        );
        // The text of a failure does not cross.
        writer.put(1, [flag(output.failure.is_some())]);
    }

    /// `numbers` has `output_length` entries, and may hold anything. `output` was made from the same
    /// declaration. Indices and numbers are left to the checks of the game.
    pub fn read_output(&self, numbers: &[f64], output: &mut StepOutput) -> Result<(), String> {
        let mut reader = Reader(numbers);
        let wheels = reader.take(3 * self.wheel_groups).as_chunks::<3>().0.iter();
        for (effort, numbers) in output.wheels.iter_mut().zip(wheels) {
            effort.driving_newtons = numbers[0];
            effort.braking_newtons = numbers[1];
            effort.sanded_share = numbers[2];
        }
        output.track_brake_newtons = reader.number();
        let flows = reader.take(2 * self.pipes).as_chunks::<2>().0.iter();
        for (flow, numbers) in output.pipe_flows.iter_mut().zip(flows) {
            flow.source_bar = numbers[0];
            flow.rate_per_second = numbers[1];
        }
        output.line_current_amperes = reader.number();

        let moved_count = read_count(reader.number(), MOST_MOVED_CONTROLS, "moved controls")?;
        let moved = reader.take(2 * MOST_MOVED_CONTROLS);
        output.moved_controls.clear();
        for numbers in moved.as_chunks::<2>().0.iter().take(moved_count) {
            output
                .moved_controls
                .push((read_index(numbers[0])?, numbers[1]));
        }
        let refusal = reader.number();
        output.refusal = if refusal == -1.0 {
            None
        } else {
            Some(read_index(refusal)?)
        };
        let event_count = read_count(reader.number(), MOST_EVENTS, "events")?;
        output.events.clear();
        for &event in &reader.take(MOST_EVENTS)[..event_count] {
            output.events.push(read_index(event)?);
        }
        let values = reader.take(2 * self.values).as_chunks::<2>().0.iter();
        for (value, numbers) in output.values.iter_mut().zip(values) {
            *value = read_value(numbers[0], numbers[1])?;
        }
        for (line, &number) in output
            .train_lines
            .iter_mut()
            .zip(reader.take(self.train_lines))
        {
            *line = number;
        }
        for (is_blocking, &number) in output.blocked_by.iter_mut().zip(reader.take(self.reasons)) {
            *is_blocking = number != 0.0;
        }
        output.safety_stop = match read_index(reader.number())? {
            0 => None,
            1 => Some(SafetyStop::NotAcknowledged),
            2 => Some(SafetyStop::ClosedSignalPassed),
            3 => Some(SafetyStop::TooFast),
            4 => Some(SafetyStop::BrakingTooWeak),
            5 => Some(SafetyStop::Vigilance),
            6 => Some(SafetyStop::PowerLost),
            7 => Some(SafetyStop::EmergencyButton),
            other => return Err(format!("unknown safety stop {other}")),
        };
        let activity = reader.take(4);
        output.activity = if activity[0] == 0.0 {
            None
        } else {
            let step = |number: f64| -> Result<u32, String> {
                u32::try_from(read_index(number)?).map_err(|_| format!("activity step {number}"))
            };
            Some(Activity {
                reason: read_index(activity[1])?,
                step: step(activity[2])?,
                step_count: step(activity[3])?,
            })
        };
        output.failure =
            (reader.number() != 0.0).then(|| "the simulation reported a failure".to_owned());
        Ok(())
    }
}

/// Fills the buffer section after section. A list that is too short leaves zeros.
struct Writer<'a>(&'a mut [f64]);

impl Writer<'_> {
    fn put(&mut self, length: usize, numbers: impl IntoIterator<Item = f64>) {
        let (section, rest) = std::mem::take(&mut self.0).split_at_mut(length);
        self.0 = rest;
        section.fill(0.0);
        for (slot, number) in section.iter_mut().zip(numbers) {
            *slot = number;
        }
    }
}

struct Reader<'a>(&'a [f64]);

impl<'a> Reader<'a> {
    fn take(&mut self, length: usize) -> &'a [f64] {
        let (section, rest) = self.0.split_at(length);
        self.0 = rest;
        section
    }

    fn number(&mut self) -> f64 {
        self.take(1)[0]
    }
}

fn flag(is_true: bool) -> f64 {
    f64::from(u8::from(is_true))
}

fn read_index(number: f64) -> Result<usize, String> {
    if number >= 0.0 && number <= f64::from(u32::MAX) && number.fract() == 0.0 {
        Ok(number as usize)
    } else {
        Err(format!("{number} is not an index"))
    }
}

fn read_count(number: f64, room: usize, list: &str) -> Result<usize, String> {
    let count = read_index(number)?;
    if count > room {
        return Err(format!("{count} {list} in one step, at most {room}"));
    }
    Ok(count)
}

/// Kind, then content.
fn write_value(value: Value) -> [f64; 2] {
    match value {
        Value::Missing => [0.0, 0.0],
        Value::Number(number) => [1.0, number],
        Value::Flag(is_true) => [2.0, flag(is_true)],
        Value::Lamp(CabLamp::Off) => [3.0, 0.0],
        Value::Lamp(CabLamp::Steady) => [3.0, 1.0],
        Value::Lamp(CabLamp::Flashing) => [3.0, 2.0],
        Value::Text(text) => {
            let mut bytes = [0; 8];
            bytes[..text.as_str().len()].copy_from_slice(text.as_str().as_bytes());
            [4.0, f64::from_le_bytes(bytes)]
        }
    }
}

fn read_value(kind: f64, content: f64) -> Result<Value, String> {
    Ok(match read_index(kind)? {
        0 => Value::Missing,
        1 => Value::Number(content),
        2 => Value::Flag(content != 0.0),
        3 => Value::Lamp(match read_index(content)? {
            0 => CabLamp::Off,
            1 => CabLamp::Steady,
            2 => CabLamp::Flashing,
            other => return Err(format!("unknown lamp state {other}")),
        }),
        4 => {
            let bytes = content.to_le_bytes();
            let length = bytes.iter().position(|&byte| byte == 0).unwrap_or(8);
            let text = std::str::from_utf8(&bytes[..length])
                .map_err(|_| "a text value is not UTF-8".to_owned())?;
            Value::Text(ShortText::new(text))
        }
        other => return Err(format!("unknown kind of value {other}")),
    })
}

#[cfg(test)]
mod tests {
    use railer_train::{PipeFlow, WheelEffort};

    use super::*;

    #[test]
    fn what_is_written_is_read_back() {
        let layout = Layout {
            controls: 2,
            wheel_groups: 2,
            pipes: 1,
            train_lines: 2,
            values: 7,
            reasons: 2,
        };
        let wheels = [
            WheelState {
                slip_speed: 1.0,
                driving_newtons: 2.0,
                braking_newtons: 3.0,
            },
            WheelState::default(),
        ];
        let input = StepInput {
            step_seconds: 0.01,
            speed: -4.0,
            line_voltage_volts: 1500.0,
            is_leading: true,
            train_length: 20.0,
            controls: &[1.0, -0.5],
            wheels: &wheels,
            pipes_bar: &[5.0],
            train_lines: &[6.0, 7.0],
        };
        let mut numbers = vec![f64::NAN; layout.input_length()];
        layout.write_input(&input, &mut numbers);
        let mut room = Vec::new();
        let read = layout.read_input(&numbers, &mut room);
        assert_eq!(format!("{read:?}"), format!("{input:?}"));

        let output = StepOutput {
            wheels: vec![
                WheelEffort {
                    driving_newtons: -1.0,
                    braking_newtons: 2.0,
                    sanded_share: 0.5,
                };
                2
            ],
            track_brake_newtons: 3.0,
            pipe_flows: vec![PipeFlow {
                source_bar: 5.0,
                rate_per_second: 4.0,
            }],
            line_current_amperes: -6.0,
            moved_controls: vec![(1, 0.5)],
            refusal: Some(1),
            events: vec![0, 1],
            values: vec![
                Value::Missing,
                Value::Number(-2.5),
                Value::Flag(true),
                Value::Lamp(CabLamp::Off),
                Value::Lamp(CabLamp::Steady),
                Value::Lamp(CabLamp::Flashing),
                Value::Text(ShortText::new("12345678")),
            ],
            train_lines: vec![8.0, 9.0],
            blocked_by: vec![false, true],
            safety_stop: Some(SafetyStop::BrakingTooWeak),
            activity: Some(Activity {
                reason: 1,
                step: 2,
                step_count: 3,
            }),
            failure: None,
        };
        let mut numbers = vec![f64::NAN; layout.output_length()];
        layout.write_output(&output, &mut numbers);
        let mut read = StepOutput {
            wheels: vec![WheelEffort::default(); 2],
            pipe_flows: vec![PipeFlow::default()],
            values: vec![Value::Missing; 7],
            train_lines: vec![0.0; 2],
            blocked_by: vec![false; 2],
            ..StepOutput::new(&VehicleDeclaration::default())
        };
        layout.read_output(&numbers, &mut read).unwrap();
        assert_eq!(format!("{read:?}"), format!("{output:?}"));
    }
}
