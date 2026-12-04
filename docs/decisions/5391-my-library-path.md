# 5391 My library path line

- Chosen: the line says "My library is empty. The first save creates <path>" while the file is absent. Create-on-save already exists (`save_to_library` makes the folder and `store::put` the file), so no change there.
- Dropped: the persisted location setting. It has its own issue, #5396 (settings storage, UI control).
