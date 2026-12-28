# Oil depot of Frontignan: references

Tanks of the depot beside the line, KP 98.7 to 99.9, right side. One shape in 12 sizes, 26 tanks. No photo is stored in the project. The name of the operator is left out.

- **Origin**: middle of the tank, on the ground (about 1.5 m NGF). The shell goes 0.8 m below.
- Positions are in `scenery.ron`, ids 37112 to 37137, from the IGN BD TOPO reservoirs. The tank at Lambert-93 760910, 6259497 is only on the orthophoto: BD TOPO has old basins there.

## Photos

| Link | What it shows |
|---|---|
| [January 2026](https://api.panoramax.xyz/#focus=pic&pic=3d090881-cc68-4766-bb06-1b871713d6b8), [the same tanks](https://api.panoramax.xyz/#focus=pic&pic=645d14fd-a8da-4e5a-a592-e64f490427a0), [from the south](https://api.panoramax.xyz/#focus=pic&pic=76cf8a1c-1e31-41a1-8bec-85db00c36462) | Near tanks: white shells, rust under the top, walkway ring, stairs along the shell |
| [Dome, January 2026](https://api.panoramax.xyz/#focus=pic&pic=0ee20a48-f5ca-4180-961b-0fc51b3528c0), [with the offices](https://api.panoramax.xyz/#focus=pic&pic=2752c1f2-6aa8-48d8-afd1-10a49ce51277) | The 50 m tank with its dome |

Not found: the large tanks at the back from close by.

## Dimensions

| Dimension | Status |
|---|---|
| Diameters | BD TOPO, grouped by size: a tank is at most 4 % larger or smaller than the real one |
| Height of the shells | IGN LiDAR HD for the 14 tanks it has, the same for those of the same size |
| Domes, cones | LiDAR for the 50 m dome and the small cones, estimated for the 71 m dome |
| Level of the floating roofs | one per size: they move with the filling |
| Rings, stairs | estimated from the photos |

## Rebuilding

From the project root:

```powershell
$blender = "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe"
& $blender --background --factory-startup --python assets/blender/optimize_building.py -- --script assets/cad/oil_depot/oil_tanks.py --model cone_28m_oil_tank --output content-packs/structures/cone_28m_oil_tank/model.glb --max-triangles 5000 --expect cone_28m_oil_tank
```

The 12 names are the keys of `TANKS`.
