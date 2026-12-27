# Supports, signs and track parts of the signals

The heads are in `REFERENCES.md`. Photos are for looking only: none is stored here.

## Photos of this line

| Link | Shows |
|---|---|
| https://commons.wikimedia.org/wiki/File:BB_22239_-_Gare_de_Sète,_2018.jpg | Gantry of the C782, C784 and C786 at Sète from the front: solid girder, post, railing, baskets, 60 and 90 boards above their Z, Nf and name plates. Behind: a violet signal on its mast, with its box and plates. Two balises in the track. **Main reference.** |
| https://commons.wikimedia.org/wiki/File:CC_6558_et_6570_quittant_Sète_en_double_traction_(juillet_2018).JPG | The other gantry of Sète in the sun (C785, C787, C789): colour, end of the beam on its post, pantograph board above the 60, uprights of the railing down to the foot of the beam |
| https://commons.wikimedia.org/wiki/File:CC_6570_sur_le_pont-levant_de_Sète_(2018).JPG | Both "current cut" boards of the Foch bridge, on their posts |
| https://commons.wikimedia.org/wiki/File:Ligne_de_Tarascon_à_Sète_près_de_Frontignan_(été_2018).JPG | Open line near Frontignan. No signal in sight |

No free photo of a signal at Frontignan or Vic-Mireval was found.

## Other photos and documents

| Link | Shows |
|---|---|
| https://commons.wikimedia.org/wiki/File:S01_570_Bf_Montpellier_Saint-Roch,_Richtung_Südwest.jpg | Gantry of the same line: basket under the beam, ladder, railing, "12 V" board, balises |
| https://commons.wikimedia.org/wiki/File:S01_566_Bf_Montpellier_Saint-Roch.jpg | Another basket with its Z, Nf and name plates |
| https://commons.wikimedia.org/wiki/File:Signalisation_SNCF_par_Cramos_sémaphore_BAL_sur_Nf.jpg | Basket from the front, Nf and name plates |
| https://commons.wikimedia.org/wiki/File:Le_signal_de_sortie_de_la_voie_J_côté_sud_de_la_gare_de_Lyon-Part-Dieu.jpg | Mast with a 60, a Z, small plates, platform and ladder |
| https://commons.wikimedia.org/wiki/File:Vue_en_contre-plongée_du_portique_des_signaux_de_sortie_de_la_gare_de_Lyon-Part-Dieu_côté_sud.jpg | Gantry from below |
| https://commons.wikimedia.org/wiki/File:La_passerelle_de_la_gare_de_Saint-Marcellin_vue_depuis_le_quai_de_la_voie_A_en_direction_de_Moirans_avec_un_portique_de_signaux_au-dessus_des_voies_B_et_C.jpg | Gantry with its ladder |
| https://commons.wikimedia.org/wiki/File:Carré,_bifurcation_Chagny_(71).JPG | Mast from the side |
| https://commons.wikimedia.org/wiki/File:Crocodile_Chagny_(71).JPG | Mast from the rear, crocodile |
| https://commons.wikimedia.org/wiki/File:L05_828_Bf_Bellegarde,_»Crocodile«.jpg | Crocodile, from above and near |
| https://commons.wikimedia.org/wiki/File:Crocodile_à_Fos-sur-Mer.JPG | Waved strips and flat strap from the front |
| https://commons.wikimedia.org/wiki/File:TIV_losange_60,_Niort_(79).jpg | Diamond board, which is not modelled |

| Link | Used for |
|---|---|
| https://lafibre.info/images/doc/198710_la_signalisation_ferroviaire_roger_retiveau.pdf | Page 2: heights of the lamps above the rails. Low signal with its two plates. GA plate. Page 63: places of the crocodile and the balises |
| https://www.jonroma.net/media/rail/opdocs/world/france/S%201%20A%20I-%20Signalisation%20au%20sol.pdf | Rules S1A: speed boards (articles 306 and 307), GA (205), G (607), chevron (302 and 608), "lower pantograph" (703), "current cut" (704) |

## Dimensions

The scale of the gantry of Sète is that of its targets, 0.60 m wide in their dimensioned drawing.

| What | Value | Source |
|---|---|---|
| Yellow lamp above the rails, on a mast | 3.67 m | confirmed, drawing |
| Girder of the gantry | 0.70 m high, solid web | measured on the photo, 0.66 to 0.70 |
| Post of the gantry | 0.56 x 0.64 m, H section | width measured (0.6 to 0.7), depth and section read on two photos, estimated |
| Floor of a basket below the girder | 2.0 m | measured on the photo |
| Railing | 1.05 m, two rails, a post every 1.5 m | measured on the photo |
| Bottom of the girder above the rails | 7.75 m | estimated: 0.85 m above the highest wire of the game, 6.9 m |
| Mast | 0.22 x 0.44 m, platform 1.24 x 1.30 m | estimated on photos |
| Foundations, thickness of steel, bolts, cable trays | | estimated |
| Nf and name plates on a mast | 0.22 x 0.30 and 0.22 x 0.15 m | estimated on the width of a mast |
| Same plates on a gantry | 0.55 x 0.52 and 0.55 x 0.28 m | measured, not modelled: the game can enlarge the others |
| Speed boards, Z, R, G, chevron | 0.60 m, then 0.50 m | estimated on a mast. On the gantry: 0.92 and 0.60 m, measured |
| Pantograph and current boards | 0.70 m | estimated on the photo of the bridge |
| Crocodile | 3.24 m, waved part 2.0 m, 0.1 m wide | estimated |
| Balise | 0.48 x 0.50 m, the two 3.0 m apart | estimated |

## Choices

- A speed board at a distance is a diamond when the cab repeats it and a square when it does not (S1A article 307). It is square here, like all those seen at Sète.
- `sign_stop_board` is the light box of the GA. Its red band is dark: the model does not light it.
- "G" announces a service track (S1A article 607).
- The chevron points down, which marks a switch. The one that points up marks where to stop at the end of sidings. The open data does not say which one stands where.
- `sign_plate` is white on black like the stopping boards of Montpellier.

## Rebuilding

From the project root, once for each name in the `MODELS` of `signal_supports.py`, `signal_signs.py` and `signal_track_parts.py`:

```powershell
$blender = "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe"
foreach ($script in "signal_supports", "signal_signs", "signal_track_parts") {
    $names = python -c "import sys; sys.path[:0] = ['assets/cad/signals']; import $script; print(*$script.MODELS)"
    foreach ($name in $names.Split(" ")) {
        & $blender --background --factory-startup --python assets/blender/optimize_building.py -- --script assets/cad/signals/$script.py --model $name --output build/signals/structures/signals/$name.glb --max-triangles 40000 --expect $name
    }
}
python assets/cad/signals/describe_models.py build/signals
```

The last command writes the sizes, attachments and triangles in `models.json`. Then copy `build/signals/structures/signals` to `content-packs/structures/signals`.
