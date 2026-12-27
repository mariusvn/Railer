"""Profiles of the stone and plaster mouldings shared by the station building and the train shed of Sète."""


def frame_profile(width):
    """Stone frame of an opening: (away from the opening, outwards)."""
    return [(0.2, -0.01), (0.2, 0.0), (0.21, 0.022), (0.245, 0.034), (0.262, 0.016), (0.285, 0.02), (0.3, 0.045),
            (width - 0.012, 0.05), (width, 0.036), (width, -0.01)]  # fmt: skip


def entablature_profile(low, top):
    """Plaster mouldings under the roof, on both walls of the shed: (outwards, height)."""
    return [(-0.1, low), (0.05, low), (0.085, low + 0.03), (0.1, low + 0.07), (0.1, low + 0.12), (0.05, low + 0.13), (0.05, low + 0.44),
            (0.075, low + 0.47), (0.09, low + 0.51), (0.09, low + 0.58), (0.055, low + 0.59), (0.055, low + 0.78), (0.07, low + 0.79), (0.07, low + 0.83),
            (0.055, low + 0.84), (0.055, low + 1.0), (0.09, low + 1.04), (0.12, low + 1.09), (0.14, low + 1.13), (0.14, low + 1.2), (0.06, low + 1.22),
            (0.06, low + 1.62), (0.09, low + 1.66), (0.09, top), (-0.1, top)]  # fmt: skip


def plinth_profile(low, top):
    return [(-0.1, low), (0.09, low), (0.09, low + 0.2), (0.065, low + 0.23), (0.065, top - 0.12), (0.085, top - 0.1), (0.1, top - 0.07),
            (0.1, top - 0.03), (0.06, top), (-0.1, top)]  # fmt: skip


def cornice_profile(low, top):
    """Stone entablature of the street front, 1.35 m high."""
    return [(-0.5, low), (0.06, low), (0.06, low + 0.13), (0.09, low + 0.15), (0.09, low + 0.25), (0.05, low + 0.27), (0.05, low + 0.6),
            (0.09, low + 0.63), (0.1, low + 0.68), (0.17, low + 0.75), (0.21, low + 0.77), (0.21, low + 0.83), (0.36, low + 0.86), (0.36, low + 1.04),
            (0.39, low + 1.07), (0.4, low + 1.13), (0.46, low + 1.2), (0.49, low + 1.26), (0.5, low + 1.28), (0.5, top), (-0.5, top)]  # fmt: skip


def capital_profile(low):
    """Head of a pilaster, 0.26 m high."""
    return [(-0.05, low), (0.02, low), (0.025, low + 0.04), (0.005, low + 0.05), (0.005, low + 0.09), (0.03, low + 0.12), (0.07, low + 0.16),
            (0.09, low + 0.18), (0.09, low + 0.25), (0.08, low + 0.26), (-0.05, low + 0.26)]  # fmt: skip


def base_profile(low, top):
    """Pedestal of a pilaster."""
    return [(-0.05, low), (0.12, low), (0.12, low + 0.3), (0.09, low + 0.33), (0.09, top - 0.14), (0.11, top - 0.12), (0.13, top - 0.09),
            (0.13, top - 0.05), (0.06, top - 0.02), (0.02, top), (-0.05, top)]  # fmt: skip


def pediment_profile():
    """Curved cornice of a pediment: (outwards along the radius, forwards)."""
    return [(-0.36, -0.9), (-0.36, 0.1), (-0.32, 0.12), (-0.3, 0.18), (-0.25, 0.23), (-0.21, 0.24), (-0.21, 0.4), (-0.17, 0.42), (-0.13, 0.46),
            (-0.05, 0.5), (0.0, 0.5), (0.0, -0.9)]  # fmt: skip
