# D129 lift bridge, Frontignan: references

Lift bridge of the D129 over the Canal du Rhône à Sète, KP 97.80, 35 m to the right of the line. Drawn lowered. No photo is stored in the project.

- **Origin**: middle of the deck, at **sea level** (0 m NGF): the road is at 2.75 m. Lambert-93 **761416, 6260845**.
- **+X** along the road towards the town centre, grid heading 2°. **+Z** towards the railway, heading in the plane of the route **92.5°**.

## Photos

| Link | What it shows |
|---|---|
| [On the deck, September 2026](https://api.panoramax.xyz/#focus=pic&pic=e728371a-87d5-4e97-ac9b-a8d210b89195) | Girders as parapets, arms, towers |
| [South-east tower](https://api.panoramax.xyz/#focus=pic&pic=894c3d1f-51a2-434b-a30f-c9079583c6f2), [from the south](https://api.panoramax.xyz/#focus=pic&pic=32424735-636b-4dee-b20b-ff71267572ff), [both sides](https://api.panoramax.xyz/#focus=pic&pic=fbd284e1-22df-4d0c-b8be-9634beb8b8df) | May 2026. Rendered towers with a louvred top, rounded hoods over the pulleys |
| [Cabin](https://api.panoramax.xyz/#focus=pic&pic=1c4e5193-1507-4d79-aec5-6e6ac929c8d6), [from the quay](https://api.panoramax.xyz/#focus=pic&pic=cd27019c-7457-4154-a7d6-9c703fe440e0) | May 2026. Cabin of the bridge keeper |

The survey says towers clad in grey metal: the photos of 2026 show a **pale ochre render**, with grey louvres only at the top.

## Dimensions

- Deck, girders, towers in plan: measured on the 2024 orthophoto, about 0.5 m.
- Height of the towers: 8.8 m above the road, estimated from two photos, about 0.5 m.
- Depth of the girders, machinery, cabin, arms: estimated from the photos.

## Rebuilding

From the project root:

```powershell
$blender = "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe"
& $blender --background --factory-startup --python assets/blender/optimize_building.py -- --script assets/cad/d129_lift_bridge/d129_lift_bridge.py --model d129_lift_bridge --output content-packs/structures/d129_lift_bridge/model.glb --max-triangles 16000 --expect d129_lift_bridge
```
