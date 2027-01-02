//! Cuts a route into squares, or changes their side:
//! `cargo run -p railer-editor --example cut_route -- <route> [side in metres, 32000 by default]`
//!
//! Without its content pack, the track and the scenery are cut alone. Run it again where the pack is,
//! to cut the imported buildings and vegetation.

use std::sync::Arc;

use anyhow::Context;

const SIDE: u32 = 32_000;

fn main() -> anyhow::Result<()> {
    let mut arguments = std::env::args().skip(1);
    let route = arguments.next().context("give the name of a route")?;
    let side = match arguments.next() {
        Some(side) => side.parse().context("the side: expected whole metres")?,
        None => SIDE,
    };
    let warning = railer_editor::rewrite(&route, |content| {
        Arc::make_mut(&mut content.route).square_side = Some(side);
        Ok(())
    })?;
    if let Some(warning) = warning {
        println!("Left as it was: {warning}");
    }
    println!("{route} is cut into squares of {side} m");
    Ok(())
}
