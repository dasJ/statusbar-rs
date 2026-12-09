use std::{
    fs::File,
    io::{self, BufRead},
};

use super::{Block, I3Block, I3Event};

#[derive(Default)]
pub struct MemoryBlock {}

impl Block for MemoryBlock {
    fn render(&self) -> Option<I3Block> {
        let mut total_mem_kb: u64 = 0;
        let mut available_mem_kb: u64 = 0;

        // Read meminfo
        let Ok(meminfo) = File::open("/proc/meminfo") else {
            return None;
        };

        for line in io::BufReader::new(meminfo).lines() {
            let Ok(line) = line else {
                continue;
            };
            let mut parts = line.split_whitespace();
            let key = parts.next().unwrap_or_default();
            let value = parts.next().unwrap_or_default();

            match key {
                "MemTotal:" => {
                    if let Ok(val) = value.parse::<u64>() {
                        total_mem_kb = val;
                    }
                }
                "MemAvailable:" => {
                    if let Ok(val) = value.parse::<u64>() {
                        available_mem_kb = val;
                    }
                }
                _ => {}
            }
        }
        #[allow(clippy::cast_precision_loss)] // Who cares
        let available_gb: f64 = available_mem_kb as f64 / 1024.0 / 1024.0;

        // warn if less than 10%
        let color = if available_mem_kb < total_mem_kb / 10 {
            Some("#ff0202".to_owned())
        } else {
            None
        };

        let full_text = if available_mem_kb > 1024 * 1024 {
            format!("{available_gb:.2} GB")
        } else {
            format!("{} MB", available_mem_kb / 1024)
        };

        Some(I3Block {
            full_text,
            short_text: Some(format!("{available_gb:.2} GB")),
            color,
            ..Default::default()
        })
    }

    fn click(&self, _: &I3Event) {}
}
