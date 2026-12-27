# Eaos wagon: references

The model follows the Eaos types 5334 and 5341 of the Rail Cargo Group fact sheet, the only source found with a full dimensioned drawing. No SNCF series with better references was found. Photos of close relatives of the same UIC 14.04 m family fill in the details. No photo or drawing is stored in the project.

## Drawings and data

| Link | What it shows |
|---|---|
| [Rail Cargo Group, Eaos 5334, 5341](https://www.railcargo.com/bg/dam/jcr:c79eced4-6f4b-402f-b167-83f773713463/eaos-fs.pdf) | Main source: side, end, top and section drawings with dimensions, data table, one side photo |
| [DB Cargo, Eaos-x 051](https://gueterwagenkatalog.dbcargo.com/catalogue/by-wagon-category/e-open-wagons/Eaos-x-051-9120456) | Second dimensioned drawing, buffer head size |
| [DB Cargo, Eaos-x 075](https://gueterwagenkatalog.dbcargo.com/catalogue/by-wagon-category/e-open-wagons/Eaos-x-075-9120462) | Three-quarter photo: top chord, ribs, corner step, buffer |
| [Srbija Kargo, Eas-z 595, 596](https://www.srbcargo.rs/wp-content/uploads/2024/Teretni%20kolski%20park/ENG%20prevod/ENG_08%20Eas%20595-596.pdf) | Data table of an equivalent wagon |

## Photos

| Link | What it shows |
|---|---|
| [Eaos 5330 022-1, Kecskemét](https://commons.wikimedia.org/wiki/File:Kecskem%C3%A9t_H-RCH_Eaos_31_55_5330_022-1_teherkocsi_2018-02-15.JPG) | Full side: rib layout, rib gussets, doors, brake wheel, colour |
| [Eaos 5331 611-0, Kecskemét](https://commons.wikimedia.org/wiki/File:Kecskem%C3%A9t-Als%C3%B3_H-RCH_Eaos_31_55_5331_611-0_teherkocsi_2018-01-25.JPG) | Side: brake cylinder, levers, end handrail, step |
| [Eaos 5931 188-6, Szeged](https://commons.wikimedia.org/wiki/File:Szeged-Tisza_D-TSSC_37_80_5931_188-6_Eaos_teherkocsi_2023-04-18.JPG) | Low three-quarter: end posts, buffers, coupler handles, rope hook, bogie |
| [Eaos 5334 060-4, Hódmezővásárhely](https://commons.wikimedia.org/wiki/File:H%C3%B3dmez%C5%91v%C3%A1s%C3%A1rhely_SK-PS%C5%BD_Eaos_5334_060-4_teherkocsi_2013-12-29.JPG) | Three-quarter: doors, hinges, locking bars |
| [Eaos-x 051](https://commons.wikimedia.org/wiki/File:DB_AG_Eaos-x_051.jpg) | Side and end: door locking bar, sill, bogies |
| [Eaos-x from above, Ennepetal](https://commons.wikimedia.org/wiki/File:Eaos-x_Ennepetalbahn_(49221149328).jpg) and [second view](https://commons.wikimedia.org/wiki/File:Eaos-x_Ennepetalbahn_(49221632421).jpg) | From above: top chord and its corners, rusty interior, end wall |
| [Eaos 5321 265-1, Vuiteboeuf](https://commons.wikimedia.org/wiki/File:FFS_Eaos_31_85_5321_265-1_Vuiteboeuf_011009.jpg) | End wall, buffers, coupling, brake hoses |
| [Welded Y25 bogie](https://commons.wikimedia.org/wiki/File:Bogie_Y25_m%C3%A9canosoud%C3%A9.jpg) | Main bogie photo: frame, opening, axle boxes, springs, Lenoir links |
| [Y25 bogie, Res wagon](https://commons.wikimedia.org/wiki/File:J33_367_Drehgestell_Y25.jpg) | Same frame, brake blocks |
| [Y25 Ls-C](https://commons.wikimedia.org/wiki/File:J41_308_Drehgestell_Y25_Ls-C.jpg) | Close-up of axle boxes, springs and wheels (other frame) |
| [Y25 Lsso(f)-D](https://commons.wikimedia.org/wiki/File:Y25_Lsso(f)-D_(1).jpg) | From the end: transom, pivot, side bearers, wheel profile (disc brakes, not modelled) |

No good photo from underneath was found.

## Dimensions

Confirmed: written on the cited source. "RCG" is the Rail Cargo Group fact sheet, "DB" the DB Cargo Eaos-x 051 page.

| Dimension | Value | Status |
|---|---|---|
| Length over buffers | 14,040 mm | confirmed, RCG and DB |
| Distance between bogie pivots | 9,000 mm | confirmed, RCG and DB |
| Bogie wheelbase | 1,800 mm | confirmed, RCG and DB |
| Wheel diameter | 920 mm | confirmed, RCG |
| Underframe length, buffer length | 12,800 and 620 mm | confirmed, RCG and DB |
| Loading width | 2,760 mm | confirmed, RCG and DB |
| Width over top chord | 3,036 mm | confirmed, RCG |
| Height above rail | 3,280 mm | confirmed, RCG |
| Floor height above rail | 1,261 mm | confirmed, RCG |
| Buffer height, spacing, head | 1,060, 1,750, 450 x 340 mm | confirmed, RCG |
| Draw hook height | 1,040 mm | confirmed, RCG |
| Distance between door centres | 6,346 mm | confirmed, RCG |
| Distance between journals | 2,000 mm | confirmed, RCG |
| Corner step height | 615 mm | confirmed, RCG |
| Track gauge | 1,435 mm | confirmed, RCG |
| Ribs, posts, sill, end wall, handrails, side steps, brake wheel | see `body.py` | estimated, measured on the RCG drawing, about ±10 mm |
| Bogie frame outline and opening | see `bogie.py` | estimated, measured on the RCG drawing and the welded Y25 photo |
| Springs, axle boxes, Lenoir links, brake blocks | see `bogie.py` | estimated from photos |
| Wheel profile, 1,360 mm between wheel backs, axle | see `wheelset.py` | estimated from common UIC values, no source checked |
| Rib depth, door relief, hinges, locking bars | see `body.py` | estimated from photos |
| Underframe members, brake cylinder, reservoir, rods | see `body.py` | estimated, partly from the RCG top view |
