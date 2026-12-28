# Pont Sadi-Carnot, Sète: references

Road bridge of 2019, 40 m to the left of the line at KP 104.85. It is the work of an architect in activity (see "Rights" in `docs/survey/vic-mireval-sete.md`), so **this model is not a copy**: a plain white bridge with straight bars, of the same place, size and colour.

- **Origin**: middle of the bridge, at sea level (0 m NGF): the road is at 4.0 m. Lambert-93 **756129.6, 6257208.9**.
- **+X** along the road towards the station, grid heading 57.5°. **+Z** towards the sea, heading in the plane of the route **148.0°**.

| Dimension | Value | Status |
|---|---|---|
| Length between the quays, width | 53 m, 11 m | orthophoto. Setec gives 48 x 11 m, the builder 56 x 13 m |
| Road level | 4.0 m NGF | IGN LiDAR HD |
| Height | 8.4 m above the road | estimated |
| Everything else | | invented on purpose |

Photos seen, only for the size and the colour: [from the deck](https://api.panoramax.xyz/#focus=pic&pic=32faae54-a251-40fd-a57f-0cb80d104485), [town side](https://api.panoramax.xyz/#focus=pic&pic=be2af54f-450e-4457-b138-cf2e36740577), March 2026.

## Rebuilding

From the project root:

```powershell
$blender = "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe"
& $blender --background --factory-startup --python assets/blender/optimize_building.py -- --script assets/cad/sadi_carnot_bridge/sadi_carnot_bridge.py --model sadi_carnot_bridge --output content-packs/structures/sadi_carnot_bridge/model.glb --max-triangles 8400 --expect sadi_carnot_bridge
```
