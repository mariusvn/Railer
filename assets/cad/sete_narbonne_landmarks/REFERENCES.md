# Bridges, tunnel and landmarks between Sète and Narbonne: references

The other P1 objects of `docs/survey/sete-narbonne.md`. No photo is stored in the project. Sète station (S001) and the Pont Foch (S004) already have their models.

| Model | Object | What it is | Triangles |
|---|---|---|---|
| `herault_rail_bridge` | S029 | Seven spans of green plate girders on stone piers | 44,000 |
| `orb_rail_bridge` | S073 | Five flat stone arches, then two small ones over the quay road | 22,000 |
| `aude_rail_bridge` | S096 | Five stone arches with a solid parapet | 15,000 |
| `malpas_tunnel_portal` | T01 | Portal, used at both ends | 5,500 |
| `malpas_tunnel_bore` | T01 | Vault between the portals: the engine draws none | 11,000 |
| `beziers_cathedral` | S072 | Cathedral, cloister and palace, seen from the south | 19,000 |
| `saint_clair_summit` | S008 | Chapel, bell tower and presbytery at the top. The hill itself is terrain | 2,200 |

## Placing the models

Placed on the route `avignon_narbonne`, by projecting these positions on its plane. Headings are from the grid north of Lambert-93.

| Model | Lambert-93 | Heading of +Z | Height, NGF |
|---|---|---|---|
| `herault_rail_bridge` | 738380.75, 6246689.8 | 169.5° | 6.4, top of the rail |
| `orb_rail_bridge` | 717096.1, 6248667.4 | 172.25° | 17.2, top of the rail |
| `aude_rail_bridge` | 704338.2, 6237427.7 | 128.0° | 10.75, top of the rail |
| `malpas_tunnel_portal`, Colombiers side | 710283.4, 6245475.0 | 114.3° | 21.6, top of the rail |
| `malpas_tunnel_portal`, Nissan side | 710075.1, 6245012.6 | 294.3° | 20.65, top of the rail |
| `malpas_tunnel_bore` | 710179.25, 6245243.8 | 114.3° | 21.12, top of the rail |
| `beziers_cathedral` | 717042.0, 6249173.1 | 191.0° | 69.0, square |
| `saint_clair_summit` | 755483.2, 6256145.3 | 236.0° | 175.5, square |

- Bridges: `X` along the line towards Sète, `Z` 0 midway between the tracks, `Y` 0 the top of the rail. **The laid track gives the final height.** Their piers go down below the river bed.
- Portals: `X` grows out of the tunnel. The vault follows the slope of the line, 0.95 m in 507 m. If the laid track is not at these heights, move the three models together.
- The stretches must be bridges and a tunnel in the track, or the ground would cover the rails.
- The ground south of the cathedral falls by about 10 m. The model goes down to -14 m. BD TOPO buildings of the cathedral, the cloister, the palace and the summit must be removed.

## Photos

| Link | What it shows |
|---|---|
| Hérault, from the bank: [1](https://api.panoramax.xyz/#focus=pic&pic=aaeb23be-8762-41b2-9bb3-afd4bee7ebd3), [2](https://api.panoramax.xyz/#focus=pic&pic=277b423c-12c2-40e3-890c-ae5d2ef901c5), June 2025 | Girders, footway on brackets, railing, corrugated deck, dressed piers. The bridge is half hidden by trees |
| [Orb, 19th century](https://commons.wikimedia.org/wiki/File:Pont_sur_lOrb_a_Beziers_-_Les_Travaux_Publics_de_la_France.jpg) | Whole bridge from downstream: five flat arches, round piers, two small arches |
| [Malpas, tunnel inventory sheet 34081.1](https://www.tunnels-ferroviaires.org/fiches/tu34/34081.1.pdf) | Two photos and a drawing of the portal, length 502 m |
| Béziers: [from the river](https://commons.wikimedia.org/wiki/File:34500_B%C3%A9ziers,_France_-_panoramio_(4).jpg), [from the old bridge](https://commons.wikimedia.org/wiki/File:B%C3%A9ziers_Cathedral_and_Old_Bridge002.JPG), [west front](https://commons.wikimedia.org/wiki/File:Bezier_Cathedral_West_End.jpg), [apse and tower](https://commons.wikimedia.org/wiki/File:Cath%C3%A9drale_de_B%C3%A9ziers,sacristie,abside_et_tour-clocher.jpg) | Silhouette, towers, rose, belfry, cloister arches, palace |
| Mont Saint-Clair, September 2026: [square](https://api.panoramax.xyz/#focus=pic&pic=7a03f975-d2c4-46c6-8785-52aa440f7901), [corner](https://api.panoramax.xyz/#focus=pic&pic=0d725363-389f-4ede-bef1-c5b45890fdd1) | Presbytery, chapel, bell tower |

**Not found: any photo of the Aude bridge at Coursan.** The orthophoto and the LiDAR give its five spans, its pale round-nosed piers, the parapet and the refuges. The shape of the arches, their rise and the cornice are **assumed**. A photo from the bank would settle it.

## Dimensions

| Dimension | Status |
|---|---|
| Decks, piers, spans, water and rail levels | measured on the IGN LiDAR HD and the orthophoto, about 0.5 m |
| Girders, railing, deck of the Hérault bridge | type from photos, sizes estimated |
| Rise of the arches of the Orb | estimated from the old photo |
| Portal | opening 8.6 m wide and 6.45 m above the rail, estimated from photos; height of the parapet measured. The Nissan portal is assumed the same as the other |
| Inside of the tunnel, refuges | assumed |
| Cathedral, palace, summit: plans and heights | measured on the LiDAR, about 0.5 m. Openings from photos, north side of the cathedral simplified |

## Rebuilding

As in `assets/cad/midi_line_stations/REFERENCES.md`.

| Model | Script | `--max-triangles` | Painted materials |
|---|---|---|---|
| `herault_rail_bridge` | `river_bridges.py` | 60000 | `herault_rail_bridge_painted`, 2048, ground -4.6: `viaduct_stone arch_stone bridge_steel_green bridge_steel_rust` |
| `orb_rail_bridge` | `river_bridges.py` | 40000 | `orb_rail_bridge_painted`, 2048, ground -9.45: `viaduct_stone arch_stone` |
| `aude_rail_bridge` | `river_bridges.py` | 40000 | `aude_rail_bridge_painted`, 2048, ground -9.8: `viaduct_stone arch_stone` |
| `malpas_tunnel_portal` | `malpas_tunnel.py` | 16000 | `malpas_tunnel_portal_painted`, 2048, ground -0.6: `tunnel_stone tunnel_dressed_stone tunnel_rubble concrete` |
| `malpas_tunnel_bore` | `malpas_tunnel.py` | 16000 | `tunnel_lining_painted tile=8`: `tunnel_lining` |
| `beziers_cathedral` | `beziers_cathedral.py` | 60000 | `beziers_cathedral_painted`, 2048, ground 0: `cathedral_stone cathedral_carved_stone palace_render` |
| `saint_clair_summit` | `saint_clair_summit.py` | 8000 | `saint_clair_summit_painted`, 1024, ground 0: `summit_render summit_wall summit_stone` |
