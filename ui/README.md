# Studio Connector UI

The map and boss screens of the app. It builds to static files, so the Rust app can ship them in a system webview.

```
npm install
npm run dev
npm run check
npm test
npm run build
```

## Connecting real data

The screens only talk to `RoomSource` in `src/data/types.ts`: a room snapshot, the current time, a change callback and `send(command)`. `src/data/sample.ts` is the sample version. To use real data, write another `RoomSource` and pass it to `Session` in `src/main.ts`.

## The two maps

People pick a map in settings, and the choice is kept in local storage. Both are a `MapView` from `src/view.ts`, driven by the same `Session`, so replay, the log and the boss screen work the same in each.

- Mind map: `src/map/graph.ts` turns a room and a time into nodes and branches: the boss, the agents, their tasks, then the parts of the game sorted by `Room.groups`. `src/map/engine.ts` moves the nodes and draws the branches.
- 3D map: `src/data/town.ts` builds the sample town and `src/data/places.ts` says where things are in it. `src/world/` draws it with WebGL 2.

Every action is a `RoomEvent`. The log lists them, the timeline marks them, and `react` in each view picks the animation for each kind.
