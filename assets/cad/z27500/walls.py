"""Sheets made of horizontal rows, following the cross-section of the car, seen from its left side."""


def inside(rectangles, s, z):
    return any(first < s < last and low < z < high for first, last, low, high in rectangles)


def edges(rectangles):
    return {value for first, last, _, _ in rectangles for value in (first, last)}


def wall(mesh, place, heights, columns, limits, material_of):
    """`limits(z, below)` gives the ends of a line for the row below or above it.

    Cells of one material merge into strips. A strip keeps the corners of its neighbours, so the
    sheet has no crack.
    """
    rows, corners = [], {height: set() for height in heights}
    for low, high in zip(heights, heights[1:]):
        starts, ends = zip(limits(low, False), limits(high, True))
        cuts = [column for column in sorted(columns) if max(starts) + 1 < column < min(ends) - 1]
        lower, upper = [starts[0], *cuts, ends[0]], [starts[1], *cuts, ends[1]]
        strips = []
        for index in range(len(lower) - 1):
            middle = (lower[index] + lower[index + 1] + upper[index] + upper[index + 1]) / 4
            material = material_of(middle, (low + high) / 2)
            if strips and strips[-1][0] == material:
                strips[-1][2], strips[-1][4] = lower[index + 1], upper[index + 1]
            else:
                strips.append([material, lower[index], lower[index + 1], upper[index], upper[index + 1]])
        rows.append((low, high, strips))
        for material, low_start, low_end, high_start, high_end in strips:
            if material:
                corners[low].update((low_start, low_end))
                corners[high].update((high_start, high_end))
    for low, high, strips in rows:
        for material, low_start, low_end, high_start, high_end in strips:
            if not material:
                continue
            bottom = [s for s in sorted(corners[low]) if low_start <= s <= low_end]
            top = [s for s in sorted(corners[high], reverse=True) if high_start <= s <= high_end]
            mesh.polygon(material, [place(s, low) for s in bottom] + [place(s, high) for s in top])


def opening(mesh, place, rectangle, heights, depth, material, bottom_material=None):
    """Sides of an opening, from the outer skin to the inner wall."""
    first, last, low, high = rectangle
    levels = [low, *(height for height in heights if low < height < high), high]
    for bottom, top in zip(levels, levels[1:]):
        mesh.polygon(material, [place(first, bottom), place(first, bottom, depth), place(first, top, depth), place(first, top)])
        mesh.polygon(material, [place(last, bottom), place(last, top), place(last, top, depth), place(last, bottom, depth)])
    mesh.polygon(bottom_material or material, [place(first, low), place(last, low), place(last, low, depth), place(first, low, depth)])
    mesh.polygon(material, [place(first, high), place(first, high, depth), place(last, high, depth), place(last, high)])


def pane(mesh, place, rectangle, heights, depth, material="glass"):
    first, last, low, high = rectangle
    levels = [low, *(height for height in heights if low < height < high), high]
    for bottom, top in zip(levels, levels[1:]):
        mesh.polygon(material, [place(s, z, depth) for s, z in ((first, bottom), (last, bottom), (last, top), (first, top))])
