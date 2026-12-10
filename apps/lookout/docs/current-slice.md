# Current Slice: Use GB Ground Truth MOTIS data to re-check `LightCone`

### Target

We need to:
1. Visualise the 7 days as an animation, like we did for DE
2. Test `LightCone` against this new GB data:
  1. Extend evaluation framework as needed to GB e.g. ensuring we have A5 regions etc
  2. Re-test `LightCone` with exactly same params as current best config, but against GB (note that we should not require realtime at all as we don't have that yet)
