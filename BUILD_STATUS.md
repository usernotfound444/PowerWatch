# Build status

Version 1.0.0 is under Windows verification. The frontend build, lint and calculation tests have passed. Rust and packaging verification results are recorded below as they complete.

## Limitations

CPU package power and temperature, motherboard sensors and wall power are unavailable. Battery, GPU and storage readings depend on driver support. Standby details depend on available Windows events. GPU polling can wake a dedicated GPU and is disabled on battery by default.

The installer is unsigned unless a legitimate signing certificate is supplied.
