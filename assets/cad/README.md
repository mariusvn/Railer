# Rebuilding a model

From the project root. The `cad` command comes with text-to-cad (`cad.cmd` in Git Bash).

```powershell
cad run assets/cad/eaos_wagon/eaos_wagon.py

& "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe" --background --python assets/blender/optimize.py -- --input build/cad/eaos_wagon.glb --output content-packs/vehicles/eaos_wagon/model.glb --max-triangles 30000 --expect body bogie_1 bogie_2 wheelset_1 wheelset_2 wheelset_3 wheelset_4
```

The first command writes `build/cad/eaos_wagon.glb`, the second the final model. The second fails with a non-zero exit code if a node is missing.

A group becomes a moving part when it contains `origin_marker()`, placed on its axis.
