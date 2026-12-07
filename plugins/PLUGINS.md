# SaveThePlan Floating Note Plugins

Floating notes support offline `.stpplugin` packages built from `plugins/<name>/plugin.json`.

## Included Plugin

* **Whiteboard** (`plugins/whiteboard`): Offline infinite board with sticky notes, shapes, connectors, pen strokes, and frames.

## Build Package

```bash
npm run build:plugin
```

The packaged `.stpplugin` bundle is written to `plugins/dist/` and can be installed locally from the Floating Notes menu inside SaveThePlan. Plugins run inside an isolated sandbox with zero network access.
