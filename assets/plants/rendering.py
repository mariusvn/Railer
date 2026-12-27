"""Blender scenes used to draw textures and impostors."""

import struct
import zlib

import bpy
import numpy as np


def reset_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.world = bpy.data.worlds.new("dark")
    scene.render.engine = "CYCLES"
    preferences = bpy.context.preferences.addons["cycles"].preferences
    for kind in ("OPTIX", "CUDA"):
        try:
            preferences.compute_device_type = kind
        except TypeError:
            continue
        preferences.get_devices()
        for device in preferences.devices:
            device.use = device.type == kind
        scene.cycles.device = "GPU"
        break
    scene.cycles.use_denoising = False
    scene.cycles.transparent_max_bounces = 256
    scene.cycles.use_adaptive_sampling = False
    scene.render.film_transparent = True
    scene.view_settings.view_transform = "Raw"
    scene.render.image_settings.file_format = "OPEN_EXR"
    scene.render.image_settings.color_mode = "RGBA"
    scene.render.image_settings.color_depth = "32"
    return scene


def create_flat_material(shades_with_occlusion=0.0):
    """Shows the attribute `flat_color` as it is, slightly darker between close leaves."""
    material = bpy.data.materials.new("flat")
    material.use_nodes = True
    nodes, links = material.node_tree.nodes, material.node_tree.links
    nodes.clear()
    color = nodes.new("ShaderNodeAttribute")
    color.attribute_name = "flat_color"
    occlusion = nodes.new("ShaderNodeAmbientOcclusion")
    occlusion.inputs["Distance"].default_value = shades_with_occlusion
    emission = nodes.new("ShaderNodeEmission")
    output = nodes.new("ShaderNodeOutputMaterial")
    links.new(color.outputs["Color"], occlusion.inputs["Color"])
    links.new(occlusion.outputs["Color"], emission.inputs["Color"])
    links.new(emission.outputs[0], output.inputs["Surface"])
    return material


def add_mesh_object(name, positions, triangles, material, colors=None, texture_coordinates=None):
    """`colors` maps attribute names to one linear colour per vertex."""
    mesh = bpy.data.meshes.new(name)
    mesh.vertices.add(len(positions))
    mesh.vertices.foreach_set("co", np.asarray(positions, np.float32).ravel())
    mesh.loops.add(len(triangles) * 3)
    mesh.loops.foreach_set("vertex_index", np.asarray(triangles, np.int32).ravel())
    mesh.polygons.add(len(triangles))
    mesh.polygons.foreach_set("loop_start", np.arange(0, len(triangles) * 3, 3, dtype=np.int32))
    if texture_coordinates is not None:
        layer = mesh.uv_layers.new(name="uv")
        corners = np.asarray(texture_coordinates, np.float32)[np.asarray(triangles).ravel()].copy()
        corners[:, 1] = 1 - corners[:, 1]
        layer.data.foreach_set("uv", corners.ravel())
    for attribute_name, values in (colors or {}).items():
        attribute = mesh.attributes.new(attribute_name, "FLOAT_COLOR", "POINT")
        rgba = np.ones((len(positions), 4), np.float32)
        rgba[:, :3] = values
        attribute.data.foreach_set("color", rgba.ravel())
    mesh.update(calc_edges=True)
    mesh.materials.append(material)
    item = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(item)
    return item


def render_flat(center, size, pixels, samples, height=50.0):
    """Seen from above, without perspective. Returns rows from top to bottom of premultiplied colours."""
    scene = bpy.context.scene
    camera_data = bpy.data.cameras.new("camera")
    camera_data.type = "ORTHO"
    camera_data.ortho_scale = max(size)
    camera_data.clip_end = 2 * height
    camera = bpy.data.objects.new("camera", camera_data)
    camera.location = (*center, height)
    scene.collection.objects.link(camera)
    scene.camera = camera
    scene.render.resolution_x, scene.render.resolution_y = pixels
    scene.cycles.samples = samples
    image = render_image()
    bpy.data.objects.remove(camera)
    return image


def render_image():
    scene = bpy.context.scene
    path = bpy.app.tempdir + "plant_render.exr"
    scene.render.filepath = path
    bpy.ops.render.render(write_still=True)
    image = bpy.data.images.load(path, check_existing=False)
    width, height = image.size
    pixels = np.empty(width * height * 4, np.float32)
    image.pixels.foreach_get(pixels)
    bpy.data.images.remove(image)
    return pixels.reshape(height, width, 4)[::-1].astype(float)


def encode_srgb(values):
    values = np.clip(values, 0, 1)
    return np.where(values <= 0.0031308, values * 12.92, 1.055 * values ** (1 / 2.4) - 0.055)


def save_png(path, image, is_color=True):
    """`image` holds rows from top to bottom of red, green, blue and alpha, without premultiplication."""
    image = np.array(image, float)
    if is_color:
        image[..., :3] = encode_srgb(image[..., :3])
    texels = np.round(np.clip(image, 0, 1) * 255).astype(np.uint8)
    height, width, _ = texels.shape
    rows = texels.reshape(height, -1).astype(np.int16)
    # The filter "up" makes these images about a third smaller.
    filtered = rows - np.concatenate([np.zeros_like(rows[:1]), rows[:-1]])
    lines = np.concatenate([np.full((height, 1), 2, np.uint8), (filtered % 256).astype(np.uint8)], 1)

    def chunk(kind, content):
        return struct.pack(">I", len(content)) + kind + content + struct.pack(">I", zlib.crc32(kind + content))

    header = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(
        b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(lines.tobytes(), 9)) + chunk(b"IEND", b"")
    )
