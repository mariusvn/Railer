"""Images of a plant seen from 64 directions above the horizon, for the distant ones.

The directions are those of a hemi-octahedron: a grid of 8 by 8 covers the upper half of the sphere,
its edges being the horizon. Must match shaders/vegetation_common.wgsl. Two images per variant:

- `impostor_<n>_color.png`: colour, already darkened by the occlusion, and opacity.
- `impostor_<n>_relief.png`, half as large: normal in the axes of the plant, and height towards the
  viewer in the alpha channel. Both go from -1 to 1, the height as a share of the radius.
"""

import bpy
import numpy as np
from mathutils import Matrix

from glb_writer import to_y_up
from leaf_textures import fill_transparent
from plant_geometry import normalized
from rendering import add_mesh_object, render_flat, reset_scene, save_png

FRAMES = 8
SAMPLES = 48
ROOM = 1.03


def frame_direction(column, row):
    x, y = np.array([column, row]) / (FRAMES - 1) * 2 - 1
    direction = np.array([(x + y) / 2, 0.0, (x - y) / 2])
    direction[1] = 1 - abs(direction[0]) - abs(direction[2])
    return normalized(direction)


def frame_axes(direction):
    """Right, up and towards the viewer."""
    right = normalized(np.cross([0.0, 1.0, 0.0], direction))
    return np.array([right, np.cross(direction, right), direction])


def bounds(mesh):
    """Centre of the images above the foot of the plant, radius of the sphere they show, and size of
    the plant around its axis."""
    positions = to_y_up(mesh.positions)
    positions = positions[positions[:, 1] > -0.01]
    top = positions[:, 1].max()
    center = np.array([0.0, top / 2, 0.0])
    return {
        "center_height": float(top / 2),
        "frame_radius": float(np.linalg.norm(positions - center, axis=1).max() * ROOM),
        "crown_radius": float(np.linalg.norm(positions[:, [0, 2]], axis=1).max()),
    }


def create_material(texture_path):
    """What it shows depends on the value of the node `shown`: 0 colour, 1 normal, 2 height."""
    material = bpy.data.materials.new("impostor")
    material.use_nodes = True
    nodes, links = material.node_tree.nodes, material.node_tree.links
    nodes.clear()
    texture = nodes.new("ShaderNodeTexImage")
    texture.image = bpy.data.images.load(str(texture_path), check_existing=False)
    texture.image.colorspace_settings.name = "sRGB"
    occlusion, normal = nodes.new("ShaderNodeAttribute"), nodes.new("ShaderNodeAttribute")
    occlusion.attribute_name, normal.attribute_name = "occlusion", "encoded_normal"
    color = nodes.new("ShaderNodeVectorMath")
    color.operation = "MULTIPLY"
    links.new(texture.outputs["Color"], color.inputs[0])
    links.new(occlusion.outputs["Color"], color.inputs[1])
    geometry, separate = nodes.new("ShaderNodeNewGeometry"), nodes.new("ShaderNodeSeparateXYZ")
    links.new(geometry.outputs["Position"], separate.inputs[0])
    height = nodes.new("ShaderNodeMapRange")
    height.name = "height"
    links.new(separate.outputs["Z"], height.inputs["Value"])
    shown = nodes.new("ShaderNodeValue")
    shown.name = "shown"
    mixes = []
    for limit, second in ((0.5, normal.outputs["Color"]), (1.5, height.outputs["Result"])):
        compare = nodes.new("ShaderNodeMath")
        compare.operation = "GREATER_THAN"
        compare.inputs[1].default_value = limit
        links.new(shown.outputs[0], compare.inputs[0])
        mix = nodes.new("ShaderNodeMix")
        mix.data_type = "RGBA"
        links.new(compare.outputs[0], mix.inputs[0])
        links.new(mixes[-1].outputs[2] if mixes else color.outputs[0], mix.inputs[6])
        links.new(second, mix.inputs[7])
        mixes.append(mix)
    emission, transparent = nodes.new("ShaderNodeEmission"), nodes.new("ShaderNodeBsdfTransparent")
    links.new(mixes[-1].outputs[2], emission.inputs["Color"])
    # The same limit as in the game.
    cut = nodes.new("ShaderNodeMath")
    cut.operation = "GREATER_THAN"
    cut.inputs[1].default_value = 0.5
    links.new(texture.outputs["Alpha"], cut.inputs[0])
    surface, output = nodes.new("ShaderNodeMixShader"), nodes.new("ShaderNodeOutputMaterial")
    links.new(cut.outputs[0], surface.inputs[0])
    links.new(transparent.outputs[0], surface.inputs[1])
    links.new(emission.outputs[0], surface.inputs[2])
    links.new(surface.outputs[0], output.inputs["Surface"])
    return material


def render_impostors(directory, number, mesh, texture_path, side):
    """Returns the bounds, for the list of plants."""
    size = bounds(mesh)
    radius = size["frame_radius"]
    reset_scene()
    material = create_material(texture_path)
    positions = to_y_up(mesh.positions) - [0, size["center_height"], 0]
    encoded_normals = to_y_up(mesh.normals) * 0.5 + 0.5
    # What is under the ground would show in the images taken from the horizon.
    is_buried = (to_y_up(mesh.positions)[:, 1] < -0.02)[mesh.triangles].all(axis=1)
    plant = add_mesh_object(
        "plant", positions, mesh.triangles[~is_buried], material,
        {"occlusion": np.repeat(mesh.occlusion[:, None], 3, axis=1), "encoded_normal": encoded_normals},
        mesh.texture_coordinates,
    )
    for row in range(FRAMES):
        for column in range(FRAMES):
            view = plant if row == column == 0 else bpy.data.objects.new("view", plant.data)
            if view is not plant:
                bpy.context.scene.collection.objects.link(view)
            matrix = np.eye(4)
            matrix[:3, :3] = frame_axes(frame_direction(column, row))
            matrix[:3, 3] = [(2 * column + 1) * radius, (2 * (FRAMES - row) - 1) * radius, 0]
            view.matrix_world = Matrix(matrix.tolist())
    nodes = material.node_tree.nodes
    height = nodes["height"]
    height.inputs["From Min"].default_value, height.inputs["From Max"].default_value = -radius, radius

    extent = 2 * FRAMES * radius
    images = []
    for shown in range(3):
        nodes["shown"].outputs[0].default_value = shown
        pixels = side if shown == 0 else side // 2
        images.append(render_flat((extent / 2, extent / 2), (extent, extent), (pixels, pixels), SAMPLES, 4 * radius))
    straight = [image[..., :3] / np.maximum(image[..., 3:], 1e-4) for image in images]
    alpha = images[0][..., 3]
    color = np.dstack([fill_transparent(straight[0], alpha), alpha])
    relief_alpha = images[1][..., 3]
    relief = np.dstack([fill_transparent(straight[1], relief_alpha), fill_transparent(straight[2], relief_alpha)[..., 0]])
    save_png(directory / f"impostor_{number}_color.png", color)
    save_png(directory / f"impostor_{number}_relief.png", relief, is_color=False)
    return size
