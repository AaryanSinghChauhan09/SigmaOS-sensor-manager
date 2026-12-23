# SigmaOS-sensor-manager

Hardware sensor monitoring for SigmaOS — temperatures, fans, voltages, power.

## Features

- **Sensor Types**: Temperature, fan RPM, voltage, power, current, humidity
- **Thresholds**: Min/max warning and critical levels per sensor
- **Alerting**: Info/Warning/Critical levels with violation tracking
- **Human Values**: Unit-aware formatting (°C, RPM, V, W, A, %)
- **History**: Bounded per-sensor reading history
- **Statistics**: Averages by type, violation counts
- **JSON Persistence**: `$XDG_STATE_HOME/sigmaos/sensor-manager.json`

## CLI

```
sigmaos-sensor-manager sensors
sigmaos-sensor-manager add <id> <label> <type>
sigmaos-sensor-manager remove <id>
sigmaos-sensor-manager update <id> <value>
sigmaos-sensor-manager threshold <id> <min|max|critmin|critmax> <value>
sigmaos-sensor-manager alerts
sigmaos-sensor-manager history <id>
sigmaos-sensor-manager by-type <type>
sigmaos-sensor-manager stats
sigmaos-sensor-manager path
```

## Build & Test

```sh
cargo build
cargo test
```

## What's next

- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

## See Also

- [SigmaOS-system-monitor](https://github.com/AaryanSinghChauhan09/SigmaOS-system-monitor) — System monitor for SigmaOS
- [SigmaOS-thermal-manager](https://github.com/AaryanSinghChauhan09/SigmaOS-thermal-manager) — Thermal management and fan control
- [SigmaOS-battery-manager](https://github.com/AaryanSinghChauhan09/SigmaOS-battery-manager) — Battery monitoring and power management
