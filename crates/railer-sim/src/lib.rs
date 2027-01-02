//! Track, trains, brakes and signals. No GPU, audio or window dependency.

pub mod ai_driver;
pub mod contracts;
pub mod day_traffic;
mod depot;
pub mod economy;
pub mod format;
pub mod goods;
pub mod hand_path;
pub mod level_crossing;
pub mod line_stations;
pub mod load_condition;
pub mod mission;
mod modules;
pub mod next_trip;
mod planning;
mod planning_thread;
pub mod route_choice;
pub mod saved_world;
pub mod signals;
pub mod timetable;
pub mod track;
pub mod traffic;
pub mod train;
pub mod trip;
pub mod trip_report;
pub mod world;
pub mod yard_ways;
