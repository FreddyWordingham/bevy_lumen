# Testing bevy_lumen

Run the portable integration tests from the crate root.

```sh
cargo test --locked --tests
```

These exercise the public API through direct calls and Bevy schedules. No window, GPU, game assets or running clock are needed. The grid rebuild test uses a fixed seed, so a failure can be replayed at the reported tick and cell.

Run the renderer tests explicitly on a machine with a graphics adapter that supports sprite corrections (at least two storage buffers per shader stage).

```sh
cargo test --locked --features visualizer --test render -- --ignored
```

The renderer tests use offscreen images. They check linear RGB at selected pixels and inspect the previous frame's `LightingStats` for cache, atlas and batching behaviour. To run one case, append part of its name, for example `-- --ignored partial_atlas`.

To run both groups in one command, use `cargo test --locked --all-features --tests -- --include-ignored`. Performance timings are kept separately in `benches/`.
