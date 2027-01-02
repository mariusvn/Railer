"""python assets/blender/contact_sheet.py OUT.jpg COLUMNS CELL_WIDTH IMAGE [IMAGE ...]: pictures side by side, with their names."""

import sys
from pathlib import Path

from PIL import Image, ImageDraw

out, columns, cell, *files = sys.argv[1:]
columns, cell, cells = int(columns), int(cell), []
for file in files:
    image = Image.open(file).convert("RGB")
    image = image.resize((cell, round(image.height * cell / image.width)), Image.LANCZOS)
    ImageDraw.Draw(image).text((6, 4), Path(file).stem[-60:], fill="yellow", stroke_width=2, stroke_fill="black")
    cells.append(image)
rows = [cells[k : k + columns] for k in range(0, len(cells), columns)]
sheet, top = Image.new("RGB", (columns * cell, sum(max(image.height for image in row) for row in rows))), 0
for row in rows:
    for column, image in enumerate(row):
        sheet.paste(image, (column * cell, top))
    top += max(image.height for image in row)
sheet.save(out, quality=90)
