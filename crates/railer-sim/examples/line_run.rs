use railer_sim::format::{read_file, signalling::SignallingFile, track::*, vehicle::VehicleFile};
use railer_sim::track::Track;
use railer_sim::train::{Reverser, Train, TrainId};
use railer_sim::trip::{PlatformCall, Trip};
use railer_sim::world::{Event, STEP_SECONDS, World};
use std::path::Path;
fn main() {
    let file: TrackFile =
        read_file(Path::new("content/routes/vic_mireval_sete/track.ron")).unwrap();
    let vehicle: VehicleFile = read_file(Path::new("content/vehicles/z27500/vehicle.ron")).unwrap();
    let track = Track::new(&file).unwrap();
    let list: Vec<_> = track
        .platforms()
        .iter()
        .map(|p| (p.id, p.station.clone(), p.track.clone()))
        .collect();
    println!("{list:?}");
    let verbose = std::env::args().nth(1);
    for from in &list {
        for to in &list {
            if from.1 == to.1 {
                continue;
            }
            let calls = [
                PlatformCall {
                    platform: from.0,
                    is_stop: true,
                },
                PlatformCall {
                    platform: to.0,
                    is_stop: true,
                },
            ];
            let label = format!("{} {} -> {} {}", from.1, from.2, to.1, to.2);
            let trip = match Trip::find(&track, &calls, vehicle.shape.length) {
                Ok(t) => t,
                Err(e) => {
                    println!("{label}: no trip, {e:#}");
                    continue;
                }
            };
            let start = trip.start_distance().unwrap();
            let end = trip.stops.last().unwrap().end_distance - 2.0;
            let mut world = World::with_signalling(
                Track::new(&file).unwrap(),
                read_file::<SignallingFile>(Path::new("content/signalling/france.ron")).unwrap(),
            );
            world.trains.insert(
                TrainId(1),
                Train::new(trip.path, start, &[&vehicle]).unwrap(),
            );
            let is_verbose = verbose.as_deref() == Some(label.as_str());
            let (mut speed, mut seconds, mut closed, mut alarms, mut braked, mut was_alarm) =
                (0.0f64, 0.0f64, 0, 0, None, false);
            let clock = std::time::Instant::now();
            let mut summary = Vec::new();
            let mut last_ahead = None;
            while seconds < 3000.0 {
                let train = world.trains.get_mut(&TrainId(1)).unwrap();
                let (front, rear) = (train.front_distance(), train.rear_distance());
                if end - front < 0.3 {
                    break;
                }
                let mut allowed = (2.0 * 0.5 * (end - front)).sqrt().max(0.3);
                for s in &trip.speed_limits {
                    if let Some(v) = s.value {
                        let v = v / 3.6;
                        if s.start_distance <= front && s.end_distance > rear {
                            allowed = allowed.min(v);
                        } else if s.start_distance > front {
                            allowed = allowed.min(
                                (v * v + 2.0 * 0.5 * (s.start_distance - front - 20.0).max(0.0))
                                    .sqrt(),
                            );
                        }
                    }
                }
                if let Some(c) = train.speed_control() {
                    if let Some(p) = c.permitted_kilometres_per_hour {
                        allowed = allowed.min(p / 3.6);
                    }
                    if let Some(target) = c.target {
                        let v: f64 = target.kilometres_per_hour.max(28.0) / 3.6;
                        allowed = allowed
                            .min((v * v + 2.0 * 0.5 * (target.distance - 60.0).max(0.0)).sqrt());
                    }
                }
                speed = (speed + 0.5 * STEP_SECONDS).min(allowed);
                train.vehicles[0].speed = speed;
                train.controls.reverser = Reverser::Forward;
                train.controls.pantograph_raised = true;
                train.controls.line_breaker_closed = true;
                train.controls.acknowledge = train
                    .signal_repetition()
                    .and_then(|r| r.seconds_to_acknowledge)
                    .is_some_and(|t| t < 3.0 && t > 2.5);
                let alarm = train.speed_control().is_some_and(|c| c.is_alarm_on);
                if alarm && !was_alarm {
                    alarms += 1;
                    if is_verbose {
                        println!(
                            "  ALARM at {front:.0} v {:.0} {:?}",
                            speed * 3.6,
                            train.speed_control()
                        );
                    }
                }
                was_alarm = alarm;
                if train.is_stopped_by_safety_systems() && braked.is_none() {
                    braked = Some((
                        front,
                        speed * 3.6,
                        train.speed_control().and_then(|c| c.emergency_cause),
                    ));
                }
                world.step();
                seconds += STEP_SECONDS;
                for event in world.events.clone() {
                    if let Event::SignalPassed { signal, aspect, .. } = event {
                        let name = &track
                            .signals()
                            .iter()
                            .find(|s| s.id == signal)
                            .unwrap()
                            .name;
                        let a = world.signalling.aspect_at(aspect);
                        if a.stop.is_some() {
                            closed += 1;
                        }
                        summary.push(format!("{name}:{}", a.name));
                        if is_verbose {
                            println!(
                                "  {seconds:6.0}s {front:7.0} m {:4.0} km/h {name} {} | kvb {:?}",
                                speed * 3.6,
                                a.name,
                                world.trains[&TrainId(1)].speed_control().map(|c| (
                                    c.permitted_kilometres_per_hour,
                                    c.target,
                                    c.auxiliary_display,
                                    c.main_display
                                ))
                            );
                        }
                    }
                }
                let ahead = world
                    .signalling
                    .next_signal(&world.trains[&TrainId(1)].path, front)
                    .map(|(s, _)| (s, world.signalling.aspect(s).name.clone()));
                if is_verbose && ahead != last_ahead {
                    if let Some((s, n)) = &ahead {
                        println!(
                            "     ahead {} {}",
                            track.signals().iter().find(|x| x.id == *s).unwrap().name,
                            n
                        );
                    }
                    last_ahead = ahead;
                }
            }
            println!(
                "{label}: {seconds:.0} s, closed passed {closed}, alarms {alarms}, emergency {braked:?}, computed in {:?}\n    {}",
                clock.elapsed(),
                summary.join(" | ")
            );
        }
    }
}
