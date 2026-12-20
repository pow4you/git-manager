# Views

Boxes in boxes: templates and bindings.

A view reads:
- view-models (`src/viewmodels/`);
- its props: only the item it shows;
- `t()`, icons, `ui/` parts, types.

A view never imports a store, calls `api` or uses Tauri. Purely visual state (hover, focus, an open fold) may stay in the view.

During the rework, views move to view-models one group at a time.
