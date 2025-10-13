use std::{collections::HashMap, hash::Hash};

use pcd_vulkano::{operate_pcd::{load_pcd_xyz, load_pcd_xyz_nxnynz, load_pcd_xyz_rgb, save_pcd_xyz, PointXYZ}, remove_noise::remove_noise, types::{ExtractParameters, HeightMapJSON, HeightStat, HeightStats, RemoveCondition}};

// #[derive(Debug)]
// struct HeightStats {
//     max_z: f32,
//     min_z: f32,
//     mean_z: f32,
//     points: Vec<PointXYZ>,
// }

// #[derive(Debug, serde::Serialize)]
// struct HeightMapJSON {
//     grid_x: i32,
//     grid_y: i32,
//     max_z: f32,
//     min_z: f32,
//     mean_z: f32,
//     points_num: usize,
// }

// struct ExtractParameters {
//     min_z: f32,
//     max_z: f32,
//     threshold_01: f32,
//     threshold_02: f32,
//     epsilon: f32,
// }

fn create_height_maps(
    points: &[PointXYZ],
    grid_size: f32,
) -> HashMap<(i32, i32), HeightStat> {
    let (mut min_x, mut min_y) = (f32::INFINITY, f32::INFINITY);
    let (mut max_x, mut max_y) = (f32::NEG_INFINITY, f32::NEG_INFINITY);

    for p in points {
        min_x = min_x.min(p.x);
        min_y = min_y.min(p.y);
        max_x = max_x.max(p.x);
        max_y = max_y.max(p.y);
    }

    let mut grid_map: HashMap<(i32, i32), Vec<PointXYZ>> = HashMap::new();

    for p in points {
        let grid_x = ((p.x - min_x) / grid_size).floor() as i32;
        let grid_y = ((p.y - min_y) / grid_size).floor() as i32;

        grid_map.entry((grid_x, grid_y))
            .or_insert_with(Vec::new)
            .push(p.clone());
    }

    grid_map.into_iter()
        .map(|(key, mut point_xyz)| {
            point_xyz.sort_by(|a, b| a.z.partial_cmp(&b.z).unwrap());

            let stats = HeightStat {
                max_z: point_xyz.last().unwrap().z,
                min_z: point_xyz.first().unwrap().z,
                mean_z: point_xyz.iter().map(|p| p.z).sum::<f32>() / point_xyz.len() as f32,
                points: point_xyz,
            };
            (key, stats)
        })
        .collect()
}

fn extract_person_cluster(
    height_map: &HashMap<(i32, i32), HeightStat>,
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
    height_map: &HashMap<(i32, i32), HeightStat>,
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

fn extract_min_max_z(height_map: &HashMap<(i32, i32), HeightStat>) -> (f32, f32) {
    let mut global_min_z = f32::INFINITY;
    let mut global_max_z = f32::NEG_INFINITY;

    for (_, stats) in height_map {
        if stats.min_z < global_min_z {
            global_min_z = stats.min_z;
        }
        if stats.max_z > global_max_z {
            global_max_z = stats.max_z;
        }
    }

    (global_min_z, global_max_z)
}


fn main() {
    let pcd_path = "data/input/clipped-cloud_registered_0_xyz.pcd";
    // let pcd = match load_pcd_xyz_nxnynz(pcd_path) {
    let pcd = match load_pcd_xyz(pcd_path) {
    // let pcd = match load_pcd_xyz_rgb(pcd_path) {
        Ok(points) => points,
        Err(e) => {
            eprintln!("Failed to load PCD file: {}", e);
            return;
        }
    };
    println!("Loaded {} points from {}", pcd.len(), pcd_path);

    // let start = std::time::Instant::now();

    let grid_size = 0.1;
    let mut height_map: HashMap<(i32, i32), HeightStat> = create_height_maps(&pcd, grid_size);

    let (min_z, max_z) = extract_min_max_z(&height_map);
    println!("Overall Height: {} ~ {}", min_z, max_z);

    let height_grids = HeightStats {
        min_z,
        max_z,
        height_stats: height_map,
    };

    // If you want to strict remove noise condition, set higher value (e.g., 0.7~0.9)
    let remove_cond = RemoveCondition {
        lower_z_density_threshold: 0.45,  
        upper_z_density_threshold: 0.6,  // Previously 0.2
    };

    let removed_noise_points = remove_noise(&height_grids, remove_cond.clone());

    height_map = create_height_maps(&removed_noise_points, grid_size);

    let output_file_path = format!("data/output/height_map-{}.json", &grid_size.to_string().replace('.', "_"));
    match save_height_map_to_json(&height_map, &output_file_path) {
        Ok(()) => println!("Successfully saved height map to {}", output_file_path),
        Err(e) => eprintln!("Failed to save height map: {}", e),
    }

    println!("Extracted points count: {}", removed_noise_points.len());
    println!("Remove condition: {:?}", remove_cond);
    let output_pcd_path = "data/output/removed-ceiling-clipped-cloud_registered_0_xyz.pcd";
    match save_pcd_xyz(&removed_noise_points, &output_pcd_path) {
        Ok(()) => println!("Successfully saved extracted points to {}", output_pcd_path),
        Err(e) => eprintln!("Failed to save extracted points: {}", e),
    }

    // let (min_z, max_z) = extract_min_max_z(&height_map);
    // println!("Overall Height: {} ~ {}", min_z, max_z);

    // let height_grids = HeightStats {
    //     min_z,
    //     max_z,
    //     height_stats: height_map,
    // };

    // // If you want to strict remove noise condition, set higher value (e.g., 0.7~0.9)
    // let remove_cond = RemoveCondition {
    //     lower_z_density_threshold: 0.45,  
    //     upper_z_density_threshold: 0.6,  // Previously 0.2
    // };

    // let removed_noise_points = remove_noise(&height_grids, remove_cond.clone());

    // // let extracted_points = extract_person_cluster(
    // //     &height_map,
    // //     &ExtractParameters {
    // //         min_z: 0.5,
    // //         max_z: 2.0,
    // //         threshold_01: 0.25,
    // //         threshold_02: 0.5,
    // //         epsilon: 0.05,
    // //     }
    // // );

    // let duration = start.elapsed();
    // println!("Height map creation and extraction took: {:?}", duration);
    // println!("Extracted points count: {}", removed_noise_points.len());
    // println!("Remove condition: {:?}", remove_cond);
    // let output_pcd_path = "data/output/removed-ceiling-output-003.pcd";
    // match save_pcd_xyz(&removed_noise_points, &output_pcd_path) {
    //     Ok(()) => println!("Successfully saved extracted points to {}", output_pcd_path),
    //     Err(e) => eprintln!("Failed to save extracted points: {}", e),
    // }
}
