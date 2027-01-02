# The living line: passengers and road traffic

Work site opened on 2027-01-02, on the branch `claude/zen-bohr-ay32cv` (the environment imposed this name in
place of `living-line`). Enough to go on after an interruption.

## State

| Part | State |
|---|---|
| Conversion of the persons | Done: `assets/people/build_people.py`, 22 persons, 26 animations |
| Skeletal animation in the renderer | Done: `people.rs`, `renderer/people_drawer.rs`, `shaders/people.wgsl`. Seen in the game on a platform |
| Crowd on the platforms | To do |
| Boarding, alighting, seats | To do |
| Conversion of the cars | To do |
| Road traffic, level crossings | To do |

## Choices

- **Skinning in the vertex shader**, bones computed on the processor. Crowd engines with thousands of persons
  bake the animations in textures, but a platform has a hundred at most, and this allows blending and
  persons of different sizes. What keeps it cheap: shared buffers and instances, four levels of detail,
  bones that move in one image out of 2, 4 or 8 for those who are small on the screen, shadows one level
  lower and only in the first cascades, and each view draws only what it sees. Limits by quality level:
  `PeopleDetail` in `renderer/quality.rs`.
- Rocketbox announces four levels of detail, but its FBX files only hold the finest one, about 8,000
  triangles. Blender makes the others: 3,500, 1,300 and 450.
- One texture of 1024 x 1024 per person, in the format of the painted materials, compressed by
  `assets/materials/bc7.py` so that the NVIDIA tools are not needed.
- The height of the feet is corrected for each person and each animation when the files are read, and a walk
  follows the metres walked: feet neither float nor slide.

## Problems met

- Without a graphics card nothing was measured. The target is less than 0.5 ms in all, to check on the PC.
