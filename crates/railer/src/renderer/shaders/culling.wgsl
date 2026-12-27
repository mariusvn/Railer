// Chooses the draws of each view, in two steps so that they keep their order: `test_visibility` writes
// one bit per record, and `compact_draws` puts the draws of the visible ones side by side. Each
// workgroup handles one word of 32 records. Must match culling.rs and draw_group.rs.

const RECORDS_PER_WORD: u32 = 32u;
const PLANE_COUNT: u32 = 5u;

struct CullView {
    planes: array<vec4<f32>, PLANE_COUNT>,
    camera_cell: vec3<i32>,
    // Of the view, in the buffers that hold the results.
    index: u32,
    camera_offset: vec3<f32>,
    least_radius: f32,
    least_radius_per_metre: f32,
}

struct DrawRecord {
    transform: mat3x4<f32>,
    previous_transform: mat3x4<f32>,
    base_color: vec4<f32>,
    material: vec4<f32>,
    cell: vec3<i32>,
    texture_index: u32,
    sphere_center: vec3<f32>,
    sphere_radius: f32,
    first_index: u32,
    // Zero for the records that fill the end of a bucket.
    index_count: u32,
    base_vertex: i32,
    bucket: u32,
    // One bit for each view that can show it.
    views: u32,
}

struct Bucket {
    first_word: u32,
    word_count: u32,
}

struct DrawArguments {
    index_count: u32,
    instance_count: u32,
    first_index: u32,
    base_vertex: i32,
    first_instance: u32,
}

@group(0) @binding(0) var<uniform> views: array<CullView, 4>;
@group(1) @binding(0) var<storage, read> records: array<DrawRecord>;
@group(1) @binding(1) var<storage, read> buckets: array<Bucket>;
// The next three hold the results of every view, one view after the other.
@group(1) @binding(2) var<storage, read_write> visibility: array<u32>;
@group(1) @binding(3) var<storage, read_write> draw_arguments: array<DrawArguments>;
@group(1) @binding(4) var<storage, read_write> draw_counts: array<u32>;

var<workgroup> visible_records: atomic<u32>;
var<workgroup> draws_before_word: u32;

fn first_word_of_view(view_index: u32) -> u32 {
    return view_index * (arrayLength(&records) / RECORDS_PER_WORD);
}

fn is_visible(record_index: u32, view: u32) -> bool {
    let index_count = records[record_index].index_count;
    let shown_views = records[record_index].views;
    if index_count == 0u || ((shown_views >> views[view].index) & 1u) == 0u {
        return false;
    }
    let radius = records[record_index].sphere_radius;
    let center = vec3<f32>(records[record_index].cell - views[view].camera_cell)
        + (records[record_index].sphere_center - views[view].camera_offset);
    let least_radius =
        views[view].least_radius + views[view].least_radius_per_metre * length(center);
    if radius < least_radius {
        return false;
    }
    for (var index = 0u; index < PLANE_COUNT; index++) {
        let plane = views[view].planes[index];
        if dot(plane.xyz, center) + plane.w < -radius {
            return false;
        }
    }
    return true;
}

@compute @workgroup_size(32)
fn test_visibility(
    @builtin(workgroup_id) word_and_view: vec3<u32>,
    @builtin(local_invocation_index) bit: u32,
) {
    let word = word_and_view.x;
    let view = word_and_view.y;
    if is_visible(word * RECORDS_PER_WORD + bit, view) {
        atomicOr(&visible_records, 1u << bit);
    }
    workgroupBarrier();
    if bit == 0u {
        visibility[first_word_of_view(views[view].index) + word] = atomicLoad(&visible_records);
    }
}

@compute @workgroup_size(32)
fn compact_draws(
    @builtin(workgroup_id) word_and_view: vec3<u32>,
    @builtin(local_invocation_index) bit: u32,
) {
    let word = word_and_view.x;
    let view_index = views[word_and_view.y].index;
    let first_view_word = first_word_of_view(view_index);
    let bucket_index = records[word * RECORDS_PER_WORD].bucket;
    let bucket = buckets[bucket_index];
    let visible_bits = visibility[first_view_word + word];

    if bit == 0u {
        var draw_count = 0u;
        for (var previous = bucket.first_word; previous < word; previous++) {
            draw_count += countOneBits(visibility[first_view_word + previous]);
        }
        draws_before_word = draw_count;
        if word + 1u == bucket.first_word + bucket.word_count {
            draw_counts[view_index * arrayLength(&buckets) + bucket_index] =
                draw_count + countOneBits(visible_bits);
        }
    }
    let first_draw = workgroupUniformLoad(&draws_before_word);

    if (visible_bits & (1u << bit)) == 0u {
        return;
    }
    let slot = word * RECORDS_PER_WORD + bit;
    let place = (first_view_word + bucket.first_word) * RECORDS_PER_WORD
        + first_draw
        + countOneBits(visible_bits & ((1u << bit) - 1u));
    draw_arguments[place] = DrawArguments(
        records[slot].index_count,
        1u,
        records[slot].first_index,
        records[slot].base_vertex,
        slot,
    );
}
