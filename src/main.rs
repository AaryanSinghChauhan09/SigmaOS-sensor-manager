use sigmaos_sensor_manager::{Sensor, SensorManager, SensorType};
use std::path::PathBuf;
use std::process;

fn state_path() -> PathBuf {
    dirs::state_dir()
        .map(|p| p.join("sigmaos/sensor-manager.json"))
        .unwrap_or_else(|| PathBuf::from("/var/lib/sigmaos/sensor-manager.json"))
}

fn parse_type(s: &str) -> SensorType {
    match s {
        "temperature" | "temp" => SensorType::Temperature,
        "fan" => SensorType::Fan,
        "voltage" => SensorType::Voltage,
        "power" => SensorType::Power,
        "current" => SensorType::Current,
        "humidity" => SensorType::Humidity,
        _ => SensorType::Custom(s.to_string()),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: {} <command> [args]", args[0]);
        eprintln!("Commands:");
        eprintln!("  sensors                 List all sensors");
        eprintln!("  add <id> <label> <type>  Add sensor (temperature|fan|voltage|power|current|humidity)");
        eprintln!("  remove <id>             Remove sensor");
        eprintln!("  update <id> <value>     Update sensor reading");
        eprintln!("  threshold <id> <min|max|critmin|critmax> <value>  Set threshold");
        eprintln!("  alerts                  Show alerting sensors");
        eprintln!("  history <id>            Show reading history");
        eprintln!("  by-type <type>          List sensors of type");
        eprintln!("  stats                   Show statistics");
        eprintln!("  path                    Show state path");
        process::exit(1);
    }

    let mut mgr = SensorManager::new(state_path())?;

    match args[1].as_str() {
        "sensors" => {
            for s in mgr.list_sensors() {
                println!(
                    "{} [{}] {} enabled={} violations={}",
                    s.id,
                    s.sensor_type.as_str(),
                    s.human_value(),
                    s.enabled,
                    s.violation_count
                );
            }
        }
        "add" => {
            if args.len() < 5 {
                eprintln!("Usage: {} add <id> <label> <type>", args[0]);
                process::exit(1);
            }
            let sensor = Sensor::new(args[2].clone(), args[3].clone(), parse_type(&args[4]))?;
            mgr.add_sensor(sensor)?;
            mgr.save()?;
            println!("Sensor added");
        }
        "remove" => {
            if args.len() < 3 {
                eprintln!("Usage: {} remove <id>", args[0]);
                process::exit(1);
            }
            if mgr.remove_sensor(&args[2]) {
                mgr.save()?;
                println!("Sensor removed");
            } else {
                eprintln!("Sensor not found");
                process::exit(1);
            }
        }
        "update" => {
            if args.len() < 4 {
                eprintln!("Usage: {} update <id> <value>", args[0]);
                process::exit(1);
            }
            let value: i64 = args[3].parse()?;
            match mgr.update_sensor(&args[2], value) {
                Ok(Some(level)) => {
                    mgr.save()?;
                    println!("ALERT: {:?}", level);
                }
                Ok(None) => {
                    mgr.save()?;
                    println!("OK");
                }
                Err(e) => {
                    eprintln!("{}", e);
                    process::exit(1);
                }
            }
        }
        "threshold" => {
            if args.len() < 5 {
                eprintln!(
                    "Usage: {} threshold <id> <min|max|critmin|critmax> <value>",
                    args[0]
                );
                process::exit(1);
            }
            let value: i64 = args[4].parse()?;
            if let Some(s) = mgr.sensors.get_mut(&args[2]) {
                match args[3].as_str() {
                    "min" => s.min_threshold = Some(value),
                    "max" => s.max_threshold = Some(value),
                    "critmin" => s.critical_min = Some(value),
                    "critmax" => s.critical_max = Some(value),
                    _ => {
                        eprintln!("Unknown threshold type");
                        process::exit(1);
                    }
                }
                mgr.save()?;
                println!("Threshold set");
            } else {
                eprintln!("Sensor not found");
                process::exit(1);
            }
        }
        "alerts" => {
            for (s, level) in mgr.alerting_sensors() {
                println!(
                    "{} [{}] {} value={}",
                    s.id,
                    level == sigmaos_sensor_manager::AlertLevel::Critical,
                    s.label,
                    s.human_value()
                );
            }
        }
        "history" => {
            if args.len() < 3 {
                eprintln!("Usage: {} history <id>", args[0]);
                process::exit(1);
            }
            for r in mgr.get_history(&args[2]) {
                println!("{} = {}", r.at, r.value);
            }
        }
        "by-type" => {
            if args.len() < 3 {
                eprintln!("Usage: {} by-type <type>", args[0]);
                process::exit(1);
            }
            for s in mgr.sensors_by_type(&parse_type(&args[2])) {
                println!("{} {}", s.id, s.human_value());
            }
        }
        "stats" => {
            println!("Sensor Statistics:");
            println!("  Total sensors: {}", mgr.sensors.len());
            println!(
                "  Enabled: {}",
                mgr.sensors.values().filter(|s| s.enabled).count()
            );
            println!("  Alerting: {}", mgr.alerting_sensors().len());
            println!(
                "  Total violations: {}",
                mgr.sensors.values().map(|s| s.violation_count).sum::<u64>()
            );
            if let Some(avg) = mgr.average_by_type(&SensorType::Temperature) {
                println!("  Avg temperature: {:.1}°C", avg / 1000.0);
            }
        }
        "path" => println!("{}", state_path().display()),
        _ => {
            eprintln!("Unknown command: {}", args[1]);
            process::exit(1);
        }
    }
    Ok(())
}
