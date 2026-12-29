// The distance from which levels of detail are chosen: shorter ahead of the train, along its track, and
// longer far to its sides. Must match detail_focus.rs, which says why details only appear while the
// train comes closer.

struct DetailMetric {
    // Relative to the camera.
    origin: vec3<f32>,
    // Metres for each metre ahead, and how much more for each further metre.
    ahead: f32,
    // As x and z in the world.
    axis: vec2<f32>,
    ahead_growth: f32,
    // Curvature of the track towards the right of the axis.
    bend: f32,
    bend_reach: f32,
    sides: f32,
    rear: f32,
    spread: f32,
}

// `position` is relative to the camera.
fn detail_distance(position: vec3<f32>, metric: DetailMetric) -> f32 {
    let from_origin = position - metric.origin;
    let along = dot(from_origin.xz, metric.axis);
    let ahead = max(along, 0.0);
    let behind = max(-along, 0.0);
    let bent = min(ahead, metric.bend_reach);
    let across = dot(from_origin.xz, vec2<f32>(-metric.axis.y, metric.axis.x))
        - metric.bend * bent * (ahead - 0.5 * bent);
    let aside = length(vec2<f32>(across, from_origin.y));
    let along_part = ahead * (metric.ahead + metric.ahead_growth * ahead)
        + behind * (1.0 + metric.rear * behind / (behind + metric.spread));
    let side_part = aside * (1.0 + metric.sides * aside / (aside + metric.spread));
    return length(vec2<f32>(along_part, side_part));
}
