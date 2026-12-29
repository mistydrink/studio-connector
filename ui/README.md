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

The 3D town comes from `src/data/town.ts`. Each part has a track (the task that places it) and the minute it was placed, which is what makes replay work.
