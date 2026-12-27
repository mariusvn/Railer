"""Pictures of the finished plants in the sun, to compare them with the photos."""

import math

import bpy
import numpy as np
from mathutils import Euler, Vector

from rendering import add_mesh_object, reset_scene

# From the left, behind the viewer.
SUN_ANGLES = (math.radians(48), 0, math.radians(-35))
SUN_DIRECTION = tuple(Euler(SUN_ANGLES).to_matrix() @ Vector((0, 0, 1)))


def create_lit_material(texture_path):
    material = bpy.data.materials.new("lit")
    material.use_nodes = True
    nodes, links = material.node_tree.nodes, material.node_tree.links
    surface = nodes["Principled BSDF"]
    surface.inputs["Roughness"].default_value = 0.75
    texture = nodes.new("ShaderNodeTexImage")
    texture.image = bpy.data.images.load(str(texture_path), check_existing=False)
    occlusion = nodes.new("ShaderNodeAttribute")
    occlusion.attribute_name = "occlusion"
    color = nodes.new("ShaderNodeVectorMath")
    color.operation = "MULTIPLY"
    links.new(texture.outputs["Color"], color.inputs[0])
    links.new(occlusion.outputs["Color"], color.inputs[1])
    links.new(color.outputs[0], surface.inputs["Base Color"])
    cut = nodes.new("ShaderNodeMath")
    cut.operation = "GREATER_THAN"
    links.new(texture.outputs["Alpha"], cut.inputs[0])
    leaves, translucent = nodes.new("ShaderNodeMixShader"), nodes.new("ShaderNodeBsdfTranslucent")
    leaves.inputs[0].default_value = 0.4
    links.new(color.outputs[0], translucent.inputs["Color"])
    links.new(surface.outputs[0], leaves.inputs[1])
    links.new(translucent.outputs[0], leaves.inputs[2])
    visible, transparent = nodes.new("ShaderNodeMixShader"), nodes.new("ShaderNodeBsdfTransparent")
    links.new(cut.outputs[0], visible.inputs[0])
    links.new(transparent.outputs[0], visible.inputs[1])
    links.new(leaves.outputs[0], visible.inputs[2])
    links.new(visible.outputs[0], nodes["Material Output"].inputs["Surface"])
    return material


def create_game_material(texture_path):
    """Lit by the normals of the plants themselves, with the formula of the lighting pass and without
    shadows: this is where a wrong normal shows."""
    material = bpy.data.materials.new("game")
    material.use_nodes = True
    nodes, links = material.node_tree.nodes, material.node_tree.links
    nodes.clear()
    texture = nodes.new("ShaderNodeTexImage")
    texture.image = bpy.data.images.load(str(texture_path), check_existing=False)
    attributes = {}
    for name in ("occlusion", "normal"):
        attributes[name] = nodes.new("ShaderNodeAttribute")
        attributes[name].attribute_name = name

    def math(operation, first, second=None, third=None):
        node = nodes.new("ShaderNodeMath")
        node.operation = operation
        for socket, value in zip(node.inputs, (first, second, third)):
            if isinstance(value, (int, float)):
                socket.default_value = value
            elif value is not None:
                links.new(value, socket)
        return node.outputs[0]

    def scaled(color, factor):
        node = nodes.new("ShaderNodeVectorMath")
        node.operation = "SCALE"
        links.new(color, node.inputs[0])
        links.new(factor, node.inputs["Scale"])
        return node.outputs[0]

    unit = nodes.new("ShaderNodeVectorMath")
    unit.operation = "NORMALIZE"
    links.new(attributes["normal"].outputs["Vector"], unit.inputs[0])
    facing = nodes.new("ShaderNodeVectorMath")
    facing.operation = "DOT_PRODUCT"
    links.new(unit.outputs[0], facing.inputs[0])
    facing.inputs[1].default_value = SUN_DIRECTION
    to_sun = facing.outputs["Value"]
    split = nodes.new("ShaderNodeSeparateXYZ")
    links.new(unit.outputs[0], split.inputs[0])
    sky = math("MULTIPLY_ADD", split.outputs["Z"], 0.09, 0.16)
    through = math("MULTIPLY", math("MAXIMUM", math("DIVIDE", math("SUBTRACT", 0.35, to_sun), 1.35), 0.0), 0.3)
    light = math("ADD", math("ADD", math("MAXIMUM", to_sun, 0.0), sky), through)
    emission, transparent = nodes.new("ShaderNodeEmission"), nodes.new("ShaderNodeBsdfTransparent")
    emission.inputs["Strength"].default_value = 2.2
    links.new(scaled(scaled(texture.outputs["Color"], attributes["occlusion"].outputs["Fac"]), light), emission.inputs["Color"])
    surface, output = nodes.new("ShaderNodeMixShader"), nodes.new("ShaderNodeOutputMaterial")
    links.new(math("GREATER_THAN", texture.outputs["Alpha"], 0.5), surface.inputs[0])
    links.new(transparent.outputs[0], surface.inputs[1])
    links.new(emission.outputs[0], surface.inputs[2])
    links.new(surface.outputs[0], output.inputs["Surface"])
    return material


def render_preview(path, meshes, texture_path, is_like_game):
    scene = reset_scene()
    material = (create_game_material if is_like_game else create_lit_material)(texture_path)
    left = 0.0
    tallest = max(mesh.positions[:, 2].max() for mesh in meshes.values())
    for name, mesh in meshes.items():
        width = np.ptp(mesh.positions[:, 0])
        offset = [left - mesh.positions[:, 0].min(), 0, 0]
        add_mesh_object(
            name, mesh.positions + offset, mesh.triangles, material,
            {"occlusion": np.repeat(mesh.occlusion[:, None], 3, axis=1), "normal": mesh.normals}, mesh.texture_coordinates,
        )
        left += width + tallest * 0.08
    bpy.ops.mesh.primitive_plane_add(size=400)
    ground = bpy.data.materials.new("ground")
    ground.use_nodes = True
    ground.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.2, 0.17, 0.1, 1)
    bpy.context.object.data.materials.append(ground)
    scene.world.use_nodes = True
    background = scene.world.node_tree.nodes["Background"]
    background.inputs["Color"].default_value = (0.35, 0.55, 0.95, 1)
    background.inputs["Strength"].default_value = 0.9
    sun_data = bpy.data.lights.new("sun", "SUN")
    sun_data.energy = 4.5
    sun_data.color = (1, 0.93, 0.82)
    sun = bpy.data.objects.new("sun", sun_data)
    sun.rotation_euler = SUN_ANGLES
    scene.collection.objects.link(sun)
    camera_data = bpy.data.cameras.new("camera")
    camera_data.lens = 60
    camera = bpy.data.objects.new("camera", camera_data)
    pixels = (1800, max(int(1800 * tallest * 1.25 / left), 300))
    distance = left / (36 / 60) * 1.02
    camera.location = (left / 2, -distance, max(tallest * 0.45, 1.0))
    camera.rotation_euler = (math.radians(90) - math.atan2(camera.location.z - tallest * 0.5, distance), 0, 0)
    scene.collection.objects.link(camera)
    scene.camera = camera
    scene.render.resolution_x, scene.render.resolution_y = pixels
    scene.render.film_transparent = False
    scene.cycles.samples = 48
    scene.view_settings.view_transform = "AgX"
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_depth = "8"
    path.parent.mkdir(parents=True, exist_ok=True)
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)
