use crate::{operate_pcd::PointXYZ, types::{HeightStats, RemoveCondition}};


pub fn remove_noise(
    height_map: &HeightStats,
    remove_cond: RemoveCondition
) -> Vec<PointXYZ> {
    let mut filtered_points = Vec::new();

    for stats in &height_map.height_stats {
        // Separate points based on the z thresholds
        let mut lower_points: Vec<PointXYZ> = Vec::new();
        let mut upper_points: Vec<PointXYZ> = Vec::new();
        // let center_z = (height_map.min_z + height_map.max_z) / 1.3;
        let center_z = (height_map.min_z + height_map.max_z) / 1.5;

        for point in &stats.1.points {
            if point.z < center_z {
                lower_points.push(point.clone());
            } else {
                upper_points.push(point.clone());
            }
        }

        // Calculate distribution z points
        let all_height = stats.1.max_z - stats.1.min_z;
        if all_height == 0.0 {
            continue;
        }

        let lower_height = (center_z - stats.1.min_z) / all_height;
        let upper_height = (stats.1.max_z - center_z) / all_height;

        if (lower_height == 0.0) || (upper_height == 0.0) {
            continue;
        }

        let total_points = stats.1.points.len() as f32;
        if total_points == 0.0 {
            continue;
        }
        let lower_ratio = lower_points.len() as f32 / total_points;
        let upper_ratio = upper_points.len() as f32 / total_points;

        // 高さ重み付き相対密度（0~1の範囲）
        let lower_z_density = lower_ratio / lower_height;
        let upper_z_density = upper_ratio / upper_height;

        // 1.0を超える場合は1.0でクランプ
        let lower_z_density = lower_z_density.min(1.0);
        let upper_z_density = upper_z_density.min(1.0);

        // Apply filtering conditions
        // if lower_z_density > remove_cond.lower_z_density_threshold {
        //     filtered_points.extend(lower_points);
        // }
        // if upper_z_density > remove_cond.upper_z_density_threshold {
        //     filtered_points.extend(upper_points);
        // }

        // if (lower_z_density > remove_cond.lower_z_density_threshold) && (upper_z_density > remove_cond.upper_z_density_threshold) {
        //     filtered_points.extend(lower_points);
        //     filtered_points.extend(upper_points);
        // }

        if lower_z_density > remove_cond.lower_z_density_threshold {
            filtered_points.extend(lower_points);
        }
    }

    filtered_points
}