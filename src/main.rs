use core::f32;
use std::{collections::HashMap, hash::Hash};

use pcd_vulkano::operate_pcd::{load_pcd_xyz, load_pcd_xyz_rgb, save_pcd_xyz, PointXYZ};
use rayon::iter::{IntoParallelIterator, IntoParallelRefIterator, ParallelIterator};

#[derive(Debug)]
struct HeightStats {
    max_z: f32,
    min_z: f32,
    mean_z: f32,
    points: Vec<PointXYZ>,
}

#[derive(Debug, serde::Serialize)]
struct HeightMapJSON {
    grid_x: i32,
    grid_y: i32,
    max_z: f32,
    min_z: f32,
    mean_z: f32,
    points_num: usize,
}

struct ExtractParameters {
    min_z: f32,
    max_z: f32,
    threshold_01: f32,
    threshold_02: f32,
    epsilon: f32,
}

fn create_height_maps(
    points: &[PointXYZ],
    grid_size: f32,
) -> HashMap<(i32, i32), HeightStats> {
    let (min_x, min_y, max_x, max_y) = points
        .par_iter()
        .map(|p| (p.x, p.y, p.x, p.y))
        .reduce(
            || (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY),
            |acc, val| {
                (
                    acc.0.min(val.0),
                    acc.1.min(val.1),
                    acc.2.max(val.2),
                    acc.3.max(val.3),
                )
            },
        );

    let estimated_capasity = ((max_x - min_x) / grid_size) * ((max_y - min_y) / grid_size);
    let mut grid_map: HashMap<(i32, i32), Vec<PointXYZ>> = HashMap::with_capacity(estimated_capasity as usize);

    let inv_grid_size = 1.0 / grid_size;

    for p in points {
        let grid_x = ((p.x - min_x) * inv_grid_size).floor() as i32;
        let grid_y = ((p.y - min_y) * inv_grid_size).floor() as i32;

        grid_map.entry((grid_x, grid_y))
            .or_insert_with(Vec::new)
            .push(p.clone());
    }

    grid_map.into_par_iter()
        .map(|(key, mut points)| {
            let len = points.len();
            if len == 0 {
                return (key, HeightStats {
                    max_z: 0.0,
                    min_z: 0.0,
                    mean_z: 0.0,
                    points,
                });
            }

            let mut z_values: Vec<f32> = points.iter().map(|p| p.z).collect();

            let (min_z, max_z) = z_values.iter()
                .fold((f32::INFINITY, f32::NEG_INFINITY), |acc, &z| {
                    (acc.0.min(z), acc.1.max(z))
                });

            let mean_z = kahan_sum(&z_values) / len as f32;

            points.sort_unstable_by(|a, b| a.z.partial_cmp(&b.z).unwrap_or(std::cmp::Ordering::Equal));

            (key, HeightStats {
                max_z,
                min_z,
                mean_z,
                points,
            })
        })
        .collect()
}

#[inline]
fn kahan_sum(values: &[f32]) -> f32 {
    let mut sum = 0.0;
    let mut c = 0.0;
    
    for &val in values {
        let y = val - c;
        let t = sum + y;
        c = (t - sum) - y;
        sum = t;
    }
    
    sum
}

fn extract_person_cluster(
    height_map: &HashMap<(i32, i32), HeightStats>,
    extract_cond: &ExtractParameters
) -> Vec<PointXYZ>
{
    let mut extracted_points: Vec<PointXYZ> = Vec::new();

    for ((grid_x, grid_y), stats) in height_map {
        if stats.min_z < extract_cond.min_z && stats.max_z < extract_cond.max_z {
            let mut is_lower_point: bool = false;
            let mut is_upper_point: bool = false;
            for p in &stats.points {
                // Height(max_z - min_z) の threshold_01 ± ε
                if ((stats.max_z - stats.min_z) * (extract_cond.threshold_01 - extract_cond.epsilon) < p.z) &&
                    (p.z < (stats.max_z - stats.min_z) * (extract_cond.threshold_01 + extract_cond.epsilon)) {
                    // println!("Point in threshold_01: {:?}", p);
                    is_lower_point = true;
                }

                // Height(max_z - min_z) の threshold_02 ± ε
                if ((stats.max_z - stats.min_z) * (extract_cond.threshold_02 - extract_cond.epsilon) < p.z) &&
                    (p.z < (stats.max_z - stats.min_z) * (extract_cond.threshold_02 + extract_cond.epsilon)) {
                    // println!("Point in threshold_02: {:?}", p);
                    is_upper_point = true;
                }
            }

            // Extratct likes person cluster
            if is_lower_point && is_upper_point {
                // println!("Person cluster found at Grid({}, {})", grid_x, grid_y);
                extracted_points.extend(stats.points.clone());
            }
        }
    }

    extracted_points
}

fn save_height_map_to_json(
    height_map: &HashMap<(i32, i32), HeightStats>,
    save_path: &str
) -> Result<(), Box<dyn std::error::Error>> {
    let mut json_outputs = Vec::new();
    height_map.iter().for_each(|((grid_x, grid_y), stats)| {
        let json = HeightMapJSON {
            grid_x: *grid_x,
            grid_y: *grid_y,
            max_z: stats.max_z,
            min_z: stats.min_z,
            mean_z: stats.mean_z,
            points_num: stats.points.len(),
        };

        json_outputs.push(json);
    });

    let json_str = serde_json::to_string_pretty(&json_outputs).unwrap();
    std::fs::write(&save_path, json_str).unwrap();
    println!("Height map data written to {}", save_path);

    Ok(())
}


fn main() {
    let pcd_path = "data/input/xyz_only_Laser_map_5.pcd";
    let pcd = match load_pcd_xyz(pcd_path) {
    // let pcd = match load_pcd_xyz_rgb(pcd_path) {
        Ok(points) => points,
        Err(e) => {
            eprintln!("Failed to load PCD file: {}", e);
            return;
        }
    };
    println!("Loaded {} points from {}", pcd.len(), pcd_path);

    let start = std::time::Instant::now();

    let grid_size = 0.5;
    let height_map: HashMap<(i32, i32), HeightStats> = create_height_maps(&pcd, grid_size);

    // for ((gx, gy), stats) in &height_map {
    //     println!("Grid({}, {}): Height: {} ~ {}, Mean: {}, Points: {}",
    //         gx, gy, stats.min_z, stats.max_z, stats.mean_z, stats.points.len());
    // }

    let extracted_points = extract_person_cluster(
        &height_map,
        &ExtractParameters {
            min_z: 0.5,
            max_z: 2.0,
            threshold_01: 0.25,
            threshold_02: 0.5,
            epsilon: 0.05,
        }
    );

    let duration = start.elapsed();
    println!("Height map creation and extraction took: {:?}", duration);
    println!("Extracted points count: {}", extracted_points.len());
    let output_pcd_path = "data/output/extracted_person_cluster.pcd";
    match save_pcd_xyz(&extracted_points, &output_pcd_path) {
        Ok(()) => println!("Successfully saved extracted points to {}", output_pcd_path),
        Err(e) => eprintln!("Failed to save extracted points: {}", e),
    }

    let output_file_path = format!("data/output/height_map-{}.json", &grid_size.to_string().replace('.', "_"));
    save_height_map_to_json(&height_map, &output_file_path).unwrap();
}
